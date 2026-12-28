# S.A.P.I.E.N.: Architecture

This describes the game: what it is, how it plays and how it is built. A change
to how the game plays or is built changes this page in the same pull request.

A 4-seat trading game for modern terminals and the browser. It is inspired by
the 1983 game M.U.L.E., with a world, characters, art and text of its own.
**S.A.P.I.E.N.** stands for **S**emi-**A**utonomous **P**rimate for
**I**ndustry, **E**xtraction and **N**epeta.

**Ways to play**

| Where                    | What                                  |
| ------------------------ | ------------------------------------- |
| Terminal                 | Solo against bots                     |
| Browser, on GitHub Pages | Solo against bots, nothing to install |
| Terminal, over SSH       | Private games by code                 |
| Terminal, over SSH       | Public games with strangers           |

Every number here is a value in `rules.ron`, never a constant in code.

---

## 1. Goals

1. Nine rounds in about 30 minutes solo, or about 45 with four people. A quick
   game takes half as long, and a campaign three times as long.
2. One rules engine behind terminal, browser, SSH and bot simulation.
3. Same seed and same inputs give the same game.
4. Chunky, flat-coloured pixel art and synthesized sound, with the spirit of
   early-80s home computers.
5. Deadpan tone. The cats find nothing here funny.

**Not planned:** shared-keyboard play, simultaneous turns, free-text chat,
recorded audio files.

---

## 2. The round

| #   | Phase            | Who acts                             | What happens                                                                             |
| --- | ---------------- | ------------------------------------ | ---------------------------------------------------------------------------------------- |
| 1   | **Land rush**    | everyone at once                     | Each trader claims one free plot. In some rounds one more is sold                        |
| 2   | **Turns**        | one at a time, lowest standing first | Timed. Buy humans, equip them, place them, run errands. May start with a personal event. |
| 3   | **Colony event** | nobody                               | One planet-wide event, also after an Uprising                                            |
| 4   | **Production**   | nobody                               | Upkeep is paid, plots produce, humans misbehave                                          |
| 5   | **Auctions**     | everyone at once                     | Rations, Power, Alloy, then Nepeta                                                       |
| 6   | **Summary**      | nobody                               | Standings                                                                                |

Turns are never simultaneous. While waiting, players watch the active trader
live. They can also look round the map: an arrow brings it up with a box that
only they see, which moves a plot at a time and says what is known of each.
Space, or 5 seconds without an arrow, goes back to watching. The same works once
an event or a harvest has been shown and waits to be read. Bots' turns play at
1×, 2× or 4× speed in solo games, and at 1× or 2× on a server.

**Going on.** Some phases are only watched or read: the flights, an event, the
harvest, a summary and the report on an Uprising. Such a phase ends as soon as
every person has pressed Space in it. Until then a flight takes its time. The
others wait, for 20 seconds at most when several people play. For an event and
the harvest the 20 seconds begin when all of it has been shown.

If every person presses Space while a harvest is still coming up, the rest of it
comes up at once. Once they have all pressed it again, the game goes on. The
game doesn't wait for a bot, or for a person whose seat a bot has.

**The opening.** A game opens with the traders' ship flying in over the map and
landing on the base. The four traders walk out to the standings before the first
round. Then the ship lifts off and the first land rush begins. The landing, the
walk-out and the lift-off are timed phases of the rules, with their ticks in
`rules.ron`.

### 2.1 The colony map

Plots are 16 × 16 of the rules' pixels, in a square grid of 9 columns and 5 rows
that fills the world view. Section 8.4 says how large they are drawn. The colony
base takes one plot. On Temperate that is the middle one, and on other worlds it
is elsewhere, so land values shift from world to world. The other 44 can be
claimed: nine rounds hand out 36, and sales up to 8 more.

| Terrain | Rations | Power | Alloy | Nepeta |
| ------- | :-----: | :---: | :---: | :----: |
| Fertile |  **4**  |   1   |   1   | hidden |
| Flat    |    1    | **4** |   1   | hidden |
| Hills   |    1    |   1   | **4** | hidden |
| Mixed   |    2    |   2   |   2   | hidden |

Terrain shows as small marks on a plain field. A river runs through Fertile
plots. On worlds without a river each Fertile plot has a mark of its own: a pond
and a palm on Desert, a hot spring on Volcanic, and a vent on the Ice moon. Flat
plots are empty, Mixed plots have one mound, and Hills have two or three.

The map is new each game, with the same amounts of each terrain. On Temperate
one river runs straight down each side of the port, which makes 10 Fertile
plots. The 10 Hills, 8 Mixed and 16 Flat plots are scattered over the rest.
Section 5 has the numbers for the other worlds.

Each plot has a hidden Nepeta richness drawn from `[0, 0, 1, 1, 2, 3, 4]`. A
survey reveals it.

### 2.2 Land rush

Everyone gets a cursor for 10 seconds, and sees everyone else's. It moves from
plot to plot, one for each press and four a second while the key is held. Space
claims an unclaimed plot, one for each trader.

A claim is settled after half a second. Anyone who claims the same plot in that
time is level with the first, and the lowest standing gets it. So a key delayed
by 150 ms is still in time. The others may claim again while time is left.

**The land sale.** After the land rush, in about one round in three from the
second on, a free plot chosen at random is sold. It blinks on the map for 4
seconds, with its terrain and the opening price of 160 credits. Then everyone
who can pay that price may bid for it in the auction hall.

Prices climb with the best bid, and only a trader's purse limits them. The
highest bid when the time ends buys the plot, and the lower-standing trader wins
a tie. Until then anyone may walk back down, or out. A bid that beats the last
by 10 credits or more leaves at least 3 seconds on the clock, so nobody wins by
a late key.

### 2.3 Your turn

You walk your cat around in real time. A full turn is 45 seconds, or 25 if your
cat went unfed. The clock starts with your first key, or after 5 seconds. After
a personal event (section 2.7) you get 3 more seconds to read it, in which no
key counts.

**In the colony base**, seen from above, nine rooms lie along a corridor, five
above it and four below. Your turn starts in the middle of the corridor. Its
ends lead out to the map, west or east of the base, and walking onto the base's
plot leads back in. An end that would lead off the map is walled up.

You walk into a room through its opening and slide along the walls. Walking in
does nothing by itself, and Space works anywhere in the room:

| Room                     | What it does                                                  |
| ------------------------ | ------------------------------------------------------------- |
| Human Depot              | Buy a human (80 credits). It follows you                      |
| Outfitters, one per good | Equip that human for a job (25 credits)                       |
| Survey Office            | Pay 20 credits, visit a plot, learn its Nepeta richness       |
| Informant                | Pay 40 credits, once a round, for the odds of an Uprising     |
| The Vet                  | Upgrade the human with you, up to three times, for your Alloy |
| Milk Bar                 | End your turn and win something, up to 4 for each second left |

**The Vet** takes 3 Alloy for a human's first visit, 5 for the second and 7 for
the third, and does as many in one go as you can pay for. Each visit makes the
human produce 1 more unit a round in any job. It also counts in your standing
while the human is at work (section 6). Humans keep their upgrades in another
job, on another plot and under sand, and take them along when they leave.

**On the map:**

- **Place** an equipped human on your plot. If one is there already, the two
  change over.
- **Pick up** a human to re-equip or move it.
- **Overwork** one of your plots: +2 output this round, once, at a price
  (section 3). You can't in the last round, because you would never pay the
  price.
- **Inspect** any plot with a human on it. You learn whether they were plotting,
  and stop them if they were.
- **Incite** a rival's human, once a turn. This raises Unrest. The human plots
  at once and is among the first to leave in an Uprising.
- **Salvage beacon**: in one round of three, a beacon is due to light up on a
  plot chosen at random. It does so in the turn of a trader chosen at random,
  within the first 10 seconds of the clock. If that turn ends sooner, the round
  has none. The first cat to reach the plot gets 100 credits. The beacon stays
  lit for the next trader and goes out with the last turn. A round with an
  Uprising has none.

An equipped human not placed by the end of your turn wanders off to look for its
phone. You lose it.

### 2.4 Goods

| Good        | What it is for                                                                                                                                                      |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Rations** | 1 per cat and 1 per placed human, each round. Unfed humans don't work                                                                                               |
| **Power**   | 1 per working plot, except Power plots, and more on some worlds (section 5). Unpowered plots don't produce                                                          |
| **Alloy**   | The port uses 6 a round to keep shuttles flying. Low stock means fewer new humans in the Depot. The Vet takes it to upgrade a human, who then makes more in any job |
| **Nepeta**  | A plant that keeps humans calm. Cats love to eat and smell it. For soup (section 3.1), and sold off-world at a price that swings between 30 and 140                 |

The currency is credits. Each trader starts with 700 credits, 5 Rations and 3
Power, and two races with more or fewer credits (section 4). The port store
starts with 12 each of Rations, Power and Alloy.

**Depot supply:** 12 humans at the start. After that `2 + port Alloy / 4` arrive
each round, up to 6.

### 2.5 Production

```text
output = terrain yield for the job
       + 1 if you have 3+ working plots on the same job
       + 2 if overworked
       + 1 for each visit to The Vet
       + race and world modifiers
       + one of {-1, 0, 0, 0, +1}
       never below 0
```

Upkeep is paid first, so a harvest feeds the next round. The cat comes before
the humans, and the humans go in the order of their plots. A plot that can't get
all the Power it takes gets none, and leaves what there is to the next.

What the plots made comes up a unit at a time. Everyone gets their goods when
the last unit has come up.

The same-job bonus pushes traders to specialise, and specialising makes them
trade.

### 2.6 Auctions

There is one auction for each good, except a good that nobody has. Each trader
chooses to buy or sell, then walks.

- Buyers enter at the bottom and walk up to raise their bid. Sellers enter at
  the top and walk down to lower their ask. Each trader has their own column.
- When a bid and an ask meet, both traders stop. Units change hands one at a
  time while the two stay level: two a second, and four a second from the fifth
  unit on.
- Before an auction opens, traders have 4 seconds to change sides by walking
  towards the one they want. Nobody can sell without stock.
- The port store stands at both ends. It buys at the green line (60% of market)
  and sells at the red line (140%) while stock lasts.
- The store takes at most 6 units of each good from a trader per round.
- If the store is sold out, buyers may walk past the red line, up to the highest
  price in the formula below. The prices in view climb with the best bid, so the
  green line leaves the view and the store stops buying.
- Nobody bids more than they have.
- The clock runs 20 seconds, and faster when nobody moves.
- Ties go to the lower-standing trader.

Nepeta has no red line. The off-world buyer takes any amount at 80% of today's
price.

The market price is recalculated each round before the auctions, in integer
maths:

```text
demand = units needed next round + 3        // Alloy: + 15
supply = all traders' stock + port stock
price  = (price + base * demand / max(supply, 1)) / 2
price  = clamp(price, base / 2, base * 4)
```

A trader needs as much Alloy next round as the cheapest next visit to The Vet
takes among their humans at work, and as much Nepeta as the next soup takes
(section 3.1). The auction shows it as their need. In the last round nobody
needs any.

Base prices: Rations 30, Power 25, Alloy 40. Nepeta starts at 70 and moves by up
to 25 a round.

### 2.7 Events

**Personal events** hit about one turn in four, as the turn begins. Seven are
good and seven bad, and each comes once a game at most. Good ones never go to
the leader, and bad ones never go to last place. For the traders in between,
both are equally likely.

Most are 25 to 75 credits, and some are 2 or 3 units of a good. One is a human
who followed the cat home, equipped for Rations, for a trader with a plot to put
them on. Nobody loses what they don't have. Only the trader it happens to is
told, though rivals can see a turn start with a human in tow.

- "You nudged a satellite off its orbit. It was right there. Pay 50."
- "An ancestor's shipping claim has been settled in your favour. Collect 75."
- "You sat on the navigation console. Nobody will discuss it. Pay 30."

**Colony events** come one a round and are shown for 5 seconds. Each world has
its own deck of 18 cards, shuffled for each game, and a game of nine rounds goes
through half of it. One card is the world's Cat Astrophe. It comes up in about
every other game, or two in five on the Penal colony. Volcanic's deck is the
exception: it has 19 cards, and two of them are its Cat Astrophe.

| Event            | Effect                                                           |
| ---------------- | ---------------------------------------------------------------- |
| Solar Flare      | Power plots +2                                                   |
| Crop Blight      | One row of the Rations plots at work produces nothing            |
| Gravity Quake    | Alloy output halved, and some of the Nepeta moves                |
| Raider Fleet     | The port store loses all its Alloy                               |
| Supply Shuttle   | Depot refilled                                                   |
| Human Holiday    | Nobody remembers granting it. Plots produce 1 less, Unrest falls |
| Union Drive      | Placed humans cost 5 credits each. Who can't pay raises Unrest   |
| **Cat Astrophe** | Rare. The world's own disaster (section 5)                       |

Each has a scene of its own on screen (section 8.4).

A plot that an event stops has already had its upkeep, and counts for no bonus
on its job.

---

## 3. The humans

### 3.1 Unrest

Unrest is one number shared by the whole colony. Overworking pays you while
everyone carries the risk. In the story it is a calm that wears off: the humans
have the machine's own version of the parasite that makes mice stop minding
cats. Nepeta is the plant the machine made to carry it, and it goes into their
soup.

| Cause                              | Change |
| ---------------------------------- | ------ |
| Each placed human, per round       | +0.5   |
| Each overworked plot               | +3     |
| Each unfed human                   | +3     |
| Each unpowered plot                | +2     |
| Inspecting a plot that is plotting | −4     |
| Inciting a rival's plot            | +5     |
| Each human who has soup            | −0.5   |

It is stored as an integer in hundredths.

**Players never see the number**, except for an Orange trader who has the mind
that all Oranges share (section 4). They see the colony's mood, by the colour of
the humans' whispers (section 8.6):

| Unrest | Mood    | Whispers | Effects                                                                 |
| ------ | ------- | -------- | ----------------------------------------------------------------------- |
| 0–24   | Calm    | None     | None                                                                    |
| 25–49  | Uneasy  | White    | Alloy goes missing: half the time, a trader holding more than 1 loses 1 |
| 50–74  | Angry   | Amber    | Theft, and in one round of two a sabotaged plot                         |
| 75+    | Furious | Red      | All of that, and an Uprising is likely                                  |

The mood is settled once a round, as the turns begin, and the bottom line says
when it has changed. An inspection that crosses a line therefore doesn't show,
and nobody can feel for the number.

**Plotting.** As the turns begin, unless the mood is Calm, each placed human may
start to plot. The chance is 0.3% for each point of Unrest. They go on until
someone inspects them, their plot's owner takes them off it, they have soup, or
a round begins Calm. While a human is plotting, their plot whispers, and
everyone sees that. Only such a plot is ever sabotaged. It has had its upkeep,
and makes nothing that round.

**In the Jungle whispers don't carry.** There you hear a plotter only on your
own turn, out on the map, while your cat is on their plot or one next to it. Who
plots elsewhere is in nobody's view, not even a bot's. The mood is known as on
any world, and so is who incites or inspects.

The server sends clients the mood and who plots. It sends the number to nobody
but the trader who has the shared mind. The Informant sells how likely an
Uprising is in the next round, as things stand when asked, in five steps from
none to certain. Only the trader who paid is told, and the answer is forgotten
when the next round begins.

**Inciting.** A human incited by a rival starts to plot at once, even in a Calm
colony, where the whisper is white. Everyone sees it, and the owner is told who
did it. It goes on through every mood until someone inspects the human, their
owner takes them off the plot, they have soup, or there is an Uprising.

**Soup.** As a round opens, unless the mood of the last one was Calm, each
trader's Nepeta goes into the soup of their humans at work: 1 unit for each who
didn't work late. Those who plot come first, then the others in the order of
their plots. What is left stays in stock.

Whoever has soup stops plotting, even if a rival had incited them, and doesn't
start again by themselves in that round. They also stay when the others rise. A
rival can still incite them after it. Late workers get none, because soup for
everybody would take away the price of overwork.

It is served before the mood is settled and the dice for an Uprising are rolled,
so what a trader keeps or buys in an auction counts a moment later. The bottom
line tells them how much it took. Their humans' plots show a bowl until the next
round opens, and everybody sees that.

### 3.2 The Cull

As the turns would begin, the chance of an Uprising is `(Unrest − 25) × 1.2`
percent, so none comes while the colony is Calm. An Uprising replaces that
round's turns:

1. Half of the placed humans who had no soup leave their plots, rounded down.
   The incited go first, then those overworked in the round before, then others
   at random.
2. Nobody may buy, equip or place, and the base is shut.
3. The loose humans are dealt out over four hunts, so the last trader has as
   good a chance as the first. The dice decide whose human runs in which hunt.
4. Each trader in turn, the lowest standing first, has 20 seconds, on a clock
   that starts like a turn's. The cat drops to all fours in the middle of the
   map, which is in front of the base if the base is there. It runs at 48 pixels
   a second.

   A human stands still for a moment, then makes for the left or the right edge
   of the map at 30 pixels a second, and swerves round a cat that comes close. A
   pounce takes the nearest human within 8 pixels. A pounce that lands on nobody
   costs half a second. A hunt ends early when nobody is left in it.
5. Each human caught becomes 2 Rations for the hunter, whoever owned the human.
6. Each human who leaves the map, or is loose when the time is up, takes up to 3
   units from their owner's largest stock.
7. Unrest falls to 20, the colony is Calm and nobody plots. Humans cost double
   next round.

Then a report says for each trader how many humans they caught, how many Rations
that made, and what is missing from their stock. It also says what a human costs
next round.

Production and auctions then run as normal.

**A Jailbreak**, the Penal colony's own disaster, starts all this at once, even
in a Calm colony. It comes after a round's turns instead of replacing them, and
what is left on the plots then produces. The humans rise once a round at most,
so a Jailbreak due after an Uprising goes to the bottom of the deck and the next
card is turned. The Informant's answer leaves Jailbreaks out.

**Tone:** a pounce, a puff of dust, a ration tin. No blood, bodies or suffering.
The cats stand up, and nobody mentions it. They never say "Cull" or "Uprising".
On screen it is "restructuring", and the report is headed "Workforce
restructured".

### 3.3 The secret fifth trader

The humans keep score. They get 600 for each escapee. Where more of them run
that is less: 450 on the Penal colony, 510 on Volcanic and 540 on the Asteroid
belt, as little Nepeta grows on those two. In the Jungle more have soup, and it
is 660. On top of that comes the market value of everything they took and stole,
at the final prices. They have no land and no credits.

Nothing reveals this during play, and `View` has it only once the game is over.
The humans appear on the final standings a moment after the traders (section
8.4). If they have more than every trader, they have bought your ship, and
everyone else is ranked below them. If they are level with a trader, they come
after.

---

## 4. The nine races

A race sets the fur, the voice and an edge, and the player's colour sets the
suit. Several traders may be of the same race. Each person picks a colour and a
race before the game. Bots take the colours nobody picked, and the seed gives
each a race by chance.

| Race           | Who they are                     | Edge                                                                   |
| -------------- | -------------------------------- | ---------------------------------------------------------------------- |
| **Orange**     | A hive mind with one brain cell  | 1 round in 4, the mind is yours: +50% turn time and Unrest as a number |
| **Siamese**    | Diplomats who never stop talking | Store pays 10% more and charges 10% less                               |
| **Maine Coon** | Frontier miners                  | Alloy and Nepeta plots +1                                              |
| **Void**       | Stealth navigators               | Immune to bad personal events                                          |
| **Tuxedo**     | Bankers                          | 5% interest on credits each round, up to 75                            |
| **Calico**     | Gene-engineers                   | Outfits cost 10, and nothing for a human who had one before            |
| **Sphynx**     | Ancient sun priests              | Power plots +1                                                         |
| **Persian**    | Fading aristocracy               | Starts with 400 extra credits, walks 20% slower                        |
| **Stray**      | No house, no charter             | None, and 275 fewer credits. Hard mode                                 |

Only the Persian and the Stray have a drawback. An edge is data in `rules.ron`,
and no rule asks for a race by name.

**The shared mind.** All Oranges have one mind between them. The machine
improved them like the other cats, and this is what became of them. The mind is
their own, and the machine has no part in it. With two Orange traders in a game,
at most one has it in any round. Their turn is half as long again, even a short
one. A box before it says that the brain cell is theirs, and what Unrest stood
at as the turn began, in whole points. Nobody else is told, though the turn's
length shows who has it. A round with an Uprising has no turns, so the mind goes
to waste.

**The Siamese and the store.** The lines of an auction are the same for
everyone. At the store's own lines a Siamese buys at 90% of the line's price and
sells at 110%, to the nearest credit. The off-world buyer pays them 110% too. A
Siamese still needs the line's full price in hand to get there. Between traders
nothing changes.

**The Tuxedo's interest** is paid as a round opens, from the second on. Only the
Tuxedo is told, on the land rush's bottom line.

**The Void.** A bad event that was due for a Void doesn't happen, and stays in
the deck for someone else. A box before the turn says that something could not
find them.

An extra unit from a race counts like one from an upgrade: on top, before
events, and only on a plot that works. A Maine Coon's Nepeta plot makes 1 even
where there is nothing to find. The Persian is slow only on a turn, in the base
and on the map. A land rush, an auction and a hunt are as fast for everyone.
Each of the boxes gives 3 seconds to read it, like a personal event's.

---

## 5. Worlds

A world is data: terrain mix, base position, palette, rule modifiers, event
weights and its own Cat Astrophe.

| World             | Port          | Quirk                                             | Cat Astrophe                                 |
| ----------------- | ------------- | ------------------------------------------------- | -------------------------------------------- |
| **Temperate**     | Centre        | Baseline, and where you learn                     | Flood: river plots lose a round              |
| **Desert**        | Right edge    | Power +1, Fertile plots are rare                  | Sandstorm buries two plots until re-equipped |
| **Penal colony**  | Walled corner | Humans cost 40, Unrest starts at 25               | Jailbreak: forces a Cull                     |
| **Ice moon**      | Crater        | Plots take 2 Power, and none by a vent            | Deep freeze stops every plot that is cold    |
| **Jungle**        | Riverbank     | Rations +1, rich Nepeta, and whispers don't carry | Overgrowth covers every Power plot           |
| **Volcanic**      | Rim           | Alloy +1                                          | Eruption turns three plots into Hills        |
| **Asteroid belt** | Own rock      | Rations grow in greenhouses, which take 2 Power   | Collision stops a plot and those round it    |

The world is chosen in the settings (section 8.4), and another game after the
end is on the same one. For a campaign it is the first of three (section 6). A
world's changes are put into the rules when a colony is founded there, so the
game, the bots, the signs and the manual all have the same numbers.

|                             | Temperate        | Desert                        | Penal colony                        |
| --------------------------- | ---------------- | ----------------------------- | ----------------------------------- |
| Fertile, Hills, Mixed, Flat | 10, 10, 8, 16    | 5, 8, 8, 23                   | 10, 10, 8, 16                       |
| Where it is Fertile         | Along two rivers | At oases, scattered           | Along two rivers                    |
| Port                        | Middle           | Right edge, in the middle row | Bottom left corner                  |
| Deck, against Temperate's   |                  | 1 flare more, 1 blight fewer  | 1 union drive more, 1 holiday fewer |

|                             | Jungle                                           | Volcanic                       |
| --------------------------- | ------------------------------------------------ | ------------------------------ |
| Fertile, Hills, Mixed, Flat | 10, 10, 16, 8                                    | 10, 12, 8, 14                  |
| Where it is Fertile         | Along two rivers, one by the base                | At hot springs, scattered      |
| Port                        | Middle row, in the third column                  | Top edge, in the middle column |
| Nepeta's richness           | `[0, 0, 2, 3, 3, 4, 4]`                          | As elsewhere                   |
| Deck, against Temperate's   | 2 holidays more, 1 flare and 1 union drive fewer | 1 more of its own              |

|                             | Ice moon                        | Asteroid belt                     |
| --------------------------- | ------------------------------- | --------------------------------- |
| Fertile, Hills, Mixed, Flat | 5, 10, 8, 21                    | 0, 16, 14, 14                     |
| Where it is Fertile         | At vents, scattered             | Nowhere                           |
| Port                        | Fourth row, in the third column | Middle row, in the seventh column |
| Unrest at the start         | 7                               | 0, as on Temperate                |
| Power plots make            | As elsewhere                    | 1 more                            |

**A base at the left or right edge** has one way out. Anything that comes to the
base arrives over the side that is free (section 8.4).

**The Sandstorm** buries two plots at random from those at work. They make
nothing until their owner fetches the human, who then needs a new outfit at the
usual price and has to be placed again. Swapping them for another equipped human
digs the plot out too. A buried human still eats and their plot still takes
Power, but they count for no bonus and can't work late. If they walk out in an
Uprising, the sand goes with them.

**The Penal colony** has Temperate's land but other people. They cost less and
start on the edge of a bad mood. In most games they rise at least twice,
sometimes through a gate left open (section 3.2).

**The Jungle** has little open land, so Power is short there, and its Overgrowth
stops all of it for a round. By the next round it has been cut back. You have to
walk past the humans to hear them (section 3.1), so fewer plotters are stopped.

**The Eruption** comes about once a game, so on Volcanic a Cat Astrophe is not
rare. It takes three plots side by side, chosen at random. The base is never one
of them, somebody is at work on at least one, and they are not all Hills yet. If
there are no such three, nothing happens.

The plots have had their upkeep and make nothing that round, and as the next one
opens they are Hills for good. The humans stay at work, the plots stay their
owners', and the Nepeta in them stays as it was. Whoever grew something there
may want to give the human another job.

**On the Ice moon** it counts what a plot lies next to. A vent keeps its own
plot warm, and the four beside, above and below it. A warm plot takes no Power.
Any other takes 2, except a Power plot. The map shows warm land thawed, and the
line on a plot says that it is warm. For Unrest, a cold plot that gets no Power
is one unpowered plot, not two.

**The Deep freeze** stops every plot at work that isn't warm for a round.

**The Asteroid belt** has no Fertile land. Rations grow there in greenhouses,
which make 5 on any kind of land in place of the terrain's yield. Their lamps
take 2 Power, so when Power is short, food is too, a round later. There is no
night, so Power plots make 1 more.

**The Collision** picks a plot at random from those at work. That plot and up to
eight round it, but not the base, make nothing that round. The plot that was hit
has a Nepeta richness of 4 from then on, whatever it had before, and everybody
sees that. If nobody is at work, the rock goes by.

---

## 6. Winning and modes

```text
standing = credits + goods at market price + 250 per plot + 60 per placed human
         + 60, 90 and 120 for that human's visits to The Vet
```

The game is over after the last round's auctions, and the highest standing wins.
If two are level, the one in the lower seat comes first. All four standings
together decide how the colony did, in four grades from ruined to rich. The
final standings say so beside the winner's name.

| Mode         | Rules                                     |
| ------------ | ----------------------------------------- |
| **Standard** | One world, nine rounds, everything on     |
| **Quick**    | One world, five rounds, no Nepeta         |
| **Campaign** | Three worlds of nine rounds, all added up |

Modes are settings in `rules.ron`, not separate code paths. The chosen mode is
put into the rules before a world's numbers are, and no rule asks which one it
is.

**Quick** has three goods. No plot grows Nepeta and nobody can be equipped for
it, so there are no surveys and only three auctions a round. Two rooms of the
base are boarded up: Nepeta's outfitter and the Survey Office. A collision
leaves an empty hole.

Five rounds are few to make up for a poor start or for trouble to brew, so the
mode has some numbers of its own:

- What a race has more or less at the start is halved, and interest is 4%.
- Alloy costs a little more, and more of it is wanted.
- Unrest starts at 15, or where the world has it if that is more, and each human
  at work adds 0.66 a round. An uprising comes in about every other game.
- An escapee counts for a tenth more, and nobody has soup.
- The colony's grades are lower.

**A campaign** goes to three worlds, one after another. The first is the one in
the settings, the others come by chance, and none comes twice. The next world is
named once one is done, and no `View` has it before.

Each world is a whole game by itself, with the usual credits and no land or
humans at first. The four traders and their bots stay. What each trader comes to
on every world is added up, and the highest sum wins. The humans add up too, at
each world's own prices and with a quarter more for each escapee, and show
themselves after the last world.

A campaign is one `Game` that moves on, with one seed, one log and one mark.
Once the ship has left a world, the next colony and its rules take the place of
the old ones. So whatever works for a game works for a campaign: a save, a
replay, an empty chair, and coming late or back.

---

## 7. System design

### 7.1 The idea

A `Host` runs a game. It is a plain struct that takes inputs and ticks and
returns messages. It has no threads, sockets, clock or files. Every way of
playing uses the same client, with a `Host` of its own or one at the other end
of a line (section 7.5).

```text
SOLO (terminal)      [ client + Host + bots ]            one process
SOLO (browser)       [ client + Host + bots ]            one wasm module, no server
ON A SERVER          [ client ] --ssh--> [ server: a Host and bots for each game ]
BALANCE RUNS         [ Host + bots, no client ]
```

GitHub Pages serves only static files, so the browser version must carry the
whole game. That is why `Host` can't depend on an async runtime or threads.

### 7.2 Package layout

There is one Cargo package, `sapien`. Its layers are features, each turning on
the one below, so building a layer alone proves that it doesn't reach upward.

```text
sapien/
├── Cargo.toml         # one package; the layers are features
├── assets/
│   ├── rules.ron
│   ├── art.ron        # every colour
│   ├── sounds.ron     # sound effects, as notes
│   ├── tunes.ron      # music, as notes
│   ├── worlds/*.ron
│   └── sprites/*.txt
├── src/
│   ├── lib.rs
│   ├── sim/           # feature `sim`: rules and state
│   ├── bots/          # feature `sim`: the bots
│   ├── host/          # feature `sim`: Host, seats, the log, rooms, both ends of a line
│   ├── game/          # feature `game`: Bevy and plurimus, everything on screen, and the text
│   ├── audio/         # feature `audio`: the synthesizer and playback
│   ├── app/           # feature `app`: the launcher, for terminal and browser
│   ├── main.rs        # feature `app`: binary `sapien`, which calls the launcher
│   └── bin/
│       ├── sapiend/   # feature `server`: SSH, the lobby, the queue, bans, finished games
│       └── balance/   # feature `balance`: measures games of bots
├── server/            # the service file for systemd
├── packaging/         # the .deb and the .rpm
├── tests/             # the binaries, run from outside
└── web/               # index.html, boot.js, the font and two pictures
```

```text
app (sapien) ────► audio ──► game ──► sim
server (sapiend) ───────────────────► sim
```

- `sim` has no Bevy, no plurimus and no I/O. It and `game` both build for
  `wasm32-unknown-unknown`.
- `sapien` is one binary for two targets: the terminal natively, the browser as
  wasm. Its `main` only calls the library's `run`, so the launcher's argument
  parsing is tested with the rest.
- Tokio and russh appear only under `server`.
- A module's private items are `pub(in crate::sim)` and the like, never
  `pub(crate)`. That way each module sees only as much of the others as a
  separate crate would.

**Never name a binary `cat`.** It would shadow coreutils.

### 7.3 `sim`

```rust
impl Game {
    /// A seat is a person, whom the rules wait for, or a bot. The rules are those
    /// of the mode, without a world's numbers.
    pub fn new(rules: Rules, world: &World, seats: [Seat; 4], seed: u64) -> Self;
    /// Advance one tick with the inputs that arrived for it.
    pub fn step(&mut self, inputs: &[(SeatId, Input)]) -> Vec<Event>;
    pub fn view(&self, seat: SeatId) -> View;
}
```

1. **One tick is 1/20 second.** `sim` counts ticks and never reads a clock.
2. Walking is part of the rules: positions, speeds, collisions and reach are
   computed here. `Input::Walk(Some(direction))` sets intent and
   `Input::Walk(None)` stops. There are eight directions, and a diagonal step
   covers the same distance as a straight one. In an auction the same input
   moves a price.

   `Input::Overwork`, `Input::Inspect` and `Input::Incite` do one thing each in
   a turn. `Input::Act` is the one key for everything else a phase asks. In a
   phase that people only watch or read, it says that they are ready to go on.
   Every view shows who has said so.
3. **Integers only.** Positions are in 1/256 pixel, percentages in per-mille. A
   position is the ground someone stands on, so the rules know nothing of how
   large anyone is drawn.
4. No `HashMap` or `HashSet`. Their iteration order breaks determinism.
5. Randomness is `ChaCha8Rng`, with a separate stream (`set_stream`) for each
   use: the map, the plots' richness, land sales, the order of turns, colony
   events, personal events, the beacon, production, prices, the Milk Bar,
   Unrest, uprisings, races, the shared mind and the worlds of a campaign. A
   change to one doesn't disturb the others. The seed is always passed in.
6. Illegal inputs are ignored and reported as an event. They never panic.
7. `View` contains only what that seat may know. That includes:
   - the mood, which everyone knows
   - who plots, as far as whispers carry (section 3.1)
   - the Informant's answer, for whoever paid
   - Unrest in whole points, for whoever has the shared mind, on their turn
   - the humans' score, once the game is over
   - who is a person and who a bot, which is no secret

   Everything else that is hidden never leaves the host: exact Unrest, the
   humans' score before the end, unsurveyed Nepeta, rivals' survey results, what
   befell or missed a rival, and which events and worlds are still to come.
   Events go to everyone, so none of them says that something befell a trader.
   That is on the turn, in the view of the trader it is about.
8. If two traders are level, the one in the game's lower seat comes first. That
   also holds in a view whose seats are counted from another one (section 7.5).

### 7.4 `host`

```rust
impl Host {
    pub fn new(rules: Rules, world: &World, players: [Player; 4], seed: u64) -> Self;
    pub fn handle(&mut self, seat: SeatId, input: Input);
    /// Seats somebody else, from the next tick on.
    pub fn hand_over(&mut self, seat: SeatId, player: Player);
    /// Plays a tick, and returns what happened in it.
    pub fn step(&mut self) -> Vec<Event>;
    /// Plays a tick, and returns each person's view and what happened.
    pub fn tick(&mut self) -> Vec<(SeatId, Update)>;
    /// What people did so far and which seats changed hands, by tick, and the seed.
    pub fn log(&self) -> &Log;
    /// Plays a log again on a game just opened, and shows each tick to `each`.
    pub fn replay(&mut self, log: &Log, each: impl FnMut(&Self, &[Event]));
    /// A number for the whole game as it stands, hidden state and rules included.
    pub fn mark(&self) -> u64;
}
```

`Host` also owns the seats: who is human, who is a bot, and handing a seat to a
bot when someone disconnects and back when they return. The cat in the seat
stays the one it is, and stands still until its new player walks it. Anything
the player before had asked for that was not played yet is dropped. A table that
waits for everyone waits for whoever sits there now. Bots receive a `View` and
send `Input`s like anyone else, so they can't cheat.

### 7.5 A game that is far away

In solo the client has its own `Host` and calls it directly. It ticks it from
elapsed frame time, keeps its log, and holds it in a pause. A frame plays 5
ticks at most. Browsers stop animation frames in hidden tabs, and returning must
not fast-forward the game.

A game that somebody else runs is played over a line. This is what the game
needs of one, and whoever launches the game provides it:

```rust
pub trait Line: Debug + Send + Sync + 'static {
    fn send(&mut self, message: ClientMsg);
    fn poll(&mut self) -> Option<News>;           // never blocks
    fn pass(&mut self, elapsed: Duration) {}      // for a line without a clock
}
```

A message is a frame: its length in four bytes, at most 64 kB, and then
`postcard`. The client sends each input with the tick that was on its screen,
and twice a second it sends only that tick. The server sends an `Update` for
each tick. With it come what people said in that tick, the lag and everybody's
name, because somebody can come at any time and a slow client misses messages.

A line that can be lost opens itself again. It brings `News`: that it is open,
what the other end said, or that it is lost, and why.

Whenever the line opens, the client says which game it wants, by its code once
it knows it, or that it wants one with strangers. It also gives its player's
name and cat. The answer is one of three things:

- It can't play. Then the line is not tried again.
- The game has not begun yet, and who waits with it.
- The game begins. This comes with a tick of it, and with which one of its
  room's games it is.

While a line is lost, the picture stands still and the bottom line says so. The
bottom line also says that the line is slow, when nothing has come for a second
in a game that is on.

The launcher has an `Opener`. It gives `game` a line to whatever server the
player types on the title, or says what is wrong with the address:

```rust
pub trait Opener: Debug + Send + Sync + 'static {
    fn open(&self, server: &str) -> Result<Box<dyn Line>, String>;
}
```

**A choice in the waiting room is a step.** The client asks for the next suit,
race or world, or the one before, and shows what the server answers. So no press
is lost however long the line is, and two people can't come to one suit. While
the line is lost, the last thing the client heard of the room stays on screen.

- **The lag** is how many ticks after its press a key is played. It makes a walk
  as long in the game as it was on screen, and Space acts where the cat was
  seen. The lag is as long as the slowest message lately took, 3 seconds at
  most. Once 40 in a row were faster, it is as long as the slowest of those.
  Each `Guest` at the server's end has its own.
- **At 2× a message tells of two ticks**, in a bot's turn or hunt. So messages
  come as often as ever, and the client shows them at its usual pace. The second
  tick is left out unless a bot still has the turn, so that nobody's own turn
  starts in a hurry. A message that crossed such ticks doesn't count for the
  lag, because they would make the line look longer.
- **Your own cat is shown ahead.** `Far`, the client's end, plays the keys of
  the last `lag` ticks on each view before it is shown, using the rules' own
  walking. That moves the cat on a turn, the cat in a hunt, and the box in a
  land rush. It also counts down the time to read the box before a turn.

  While the lag stays the same, the cat or the box is shown where the game will
  have it that many ticks later. When the lag changes, or a pounce hits, the cat
  can jump a little. Nothing else is shown ahead: no deed, no price and nobody
  else.
- **Views are shown at the pace they were made at**, and a tenth faster for each
  that waits beyond the first. When more than 10 wait, the newest is shown at
  once, along with what happened in the others. When none has come, the whole
  picture stands still.
- **Everyone sits in the first seat.** The server's end counts each view's seats
  from the seat of the player it is for, so a client doesn't need to know which
  one it has.
- **It goes on by itself.** Nothing holds such a game: no box, no lost focus and
  no window that is too small. The cat stands still meanwhile. `f` doesn't hurry
  its bots, and the game isn't saved. A solo game that waits on the title goes
  on waiting.
- **It calls its player back.** The terminal's bell rings when their window is
  behind others and one of these begins: a land rush, their own turn or hunt, a
  land sale, or a round's first auction. It is silent with the sound off, and
  while a bot has their seat. A window counts as behind others from the moment
  it says so until the next key.
- **After it comes another one.** While its final standings are up, the client
  hears who waits for the next game. Space leads to them, and anyone still
  reading when that game begins is taken along. If a game ended while the line
  was lost, there is nothing to read, and the client goes to the waiting room by
  itself.

  After a game with strangers there is no other one, and Space leads to the
  Online box. A player whose line was lost at the end hears that there is no
  such game.

`Slow` is a line with a `Host` at its other end and no network. It takes as long
as it is told. The tests use it, and so does `--lag` (section 10.2). The line to
a server is part of the launcher, in the terminal only (section 10.1).

### 7.6 Saves and replays

Your own games and a server's finished ones are kept in one format. First comes
a byte for the format. Then, encoded with `postcard`, come how the game was
opened, who had which seat, the log and a mark. The log has the seed, what
people did and which seats changed hands, by tick. Last comes a checksum of all
that.

Opening a game plays its log again. For a whole game that takes about a tenth of
a second in a browser and less in a terminal. A key every 0.3 seconds for nine
rounds comes to about 25 kB. A campaign takes three times as long and as much.

The mark is a hash of the whole game as it stood, its rules and everything
hidden included. If the replayed game has another mark, then the rules, the
bots, a world or the code have changed since, and the game is not offered. So an
update that changes how the game plays drops the game that waits, which only a
new minor version does (section 10.1). The title says so, and the file stays
until another game takes its place.

There is one saved game, the one being played, and nobody saves by hand. It is
written when a phase, a turn, a hunt or the next good's auction begins, when
something opens over the game, and when the player leaves it or the program
ends. It is removed once the last round is over.

Two other things are kept beside it, both as `ron`. One is the settings, with
whether the intro has been seen. The other is what the Online box has: your
name, the server, the last code and cat, whether you hear what others say, and
the game you left on a server, until it is over. That is written when the box
closes, not at every letter.

`game` says what is kept, and the launcher says where:

```rust
pub trait Shelf: Debug + Send + Sync + 'static {
    fn read(&self, item: Item) -> Option<Vec<u8>>;
    fn write(&mut self, item: Item, bytes: &[u8]) -> bool;
    fn clear(&mut self, item: Item);
}
```

- Terminal: a file for each in the platform's data directory,
  `~/.local/share/sapien` on Linux, or in the folder `--data` names. A new file
  is written beside the old one and then takes its place. If two programs run at
  once, the last to write wins.
- Browser: base64 in `localStorage`, under keys that start with `sapien/`,
  because all pages of a site share it.
- Server: one file per finished game, for debugging and disputes. It is named by
  when the game ended, its code and the version that played it. `sapiend replay`
  plays one again, and says who won and whether it came to the same. The files
  take 1 GB at most, about 40,000 games, and the oldest go first. A game on a
  server isn't kept on the player's machine.

Don't write RNG state with `ron`. It failed in testing ("u128 is not
supported"), while `postcard` round-tripped it in 34 bytes.

---

## 8. Client

### 8.1 Stack

```toml
[package]
edition = "2024"
rust-version = "1.97.1"      # required by plurimus 1.2 and bevy 0.20.1

[dependencies]
plurimus       = { version = "1.2", default-features = false, features = ["ui", "2d"] }
bevy_app       = "0.20.1"
bevy_ecs       = "0.20.1"
bevy_state     = "0.20.1"
bevy_time      = "0.20.1"
bevy_transform = "0.20.1"
rand_chacha    = { version = "0.10", features = ["serde"] }
bonsai-bt      = "=0.14.0"   # the bots' trees. Pinned: it moves fast before 1.0
rodio          = { version = "0.23", default-features = false, features = ["playback"] }
serde          = { version = "1", features = ["derive"] }
ron            = "0.12"
postcard       = { version = "1", default-features = false, features = ["use-std"] }
etcetera       = "0.11"      # where the platform wants a program's files. Not on wasm
```

- Plurimus's backend depends on the target: `crossterm` natively and `web` on
  wasm, each from that target's own dependency table. Only `app` names either in
  code.
- **Don't add `ratatui` or `bevy_ratatui`.** Plurimus doesn't use
  `bevy_ratatui`, and it re-exports `ratatui_core`, `ratatui_widgets`,
  `bevy_input` and `bevy_camera`.
- The rules' dice come from `rand_chacha` alone, which keeps `getrandom` out of
  the wasm build. `rodio` gets its `wasm-bindgen` feature on wasm.
- Use individual `bevy_*` crates, not `bevy`.

### 8.2 Launchers

`game` is one plugin. `app` is a `run` function with a half for each target, and
`main.rs` only calls it.

```rust
// game
pub struct GamePlugin { /* the rules, the seed, how far away the game is */ }

// app, native
let mut app = App::new();
app.add_plugins((
    AudioPlugin,                                  // first, see 8.7
    ScheduleRunnerPlugin::run_loop(frame_time),   // 16 ms
    TerminalPlugins,
    CrosstermPlugin::default()                    // after TerminalPlugins
        .mouse(false)
        .paste(false)
        .detect_color_depth(false),               // see 8.3
));
app.insert_resource(ColorDepth::TrueColor);
app.insert_resource(Online::through(Keyed(folder))); // see 7.5, and not in a page
app.insert_resource(Storage::new(Files::new(/* --data */))); // see 7.6
app.add_plugins(GamePlugin { /* … */ });
app.add_systems(Last, ring);                  // the bell, for each message `Bell`
app.run()

// app, wasm
app.add_plugins((AudioPlugin, TerminalPlugins, WebPlugin::new().font("Unscii").fit(GridFit::Px(/* section 9 */))));
app.insert_resource(Storage::new(PageStorage));
app.add_plugins(GamePlugin { /* … */ });
app.run();
```

`WebPlugin` installs its own runner, so don't add `ScheduleRunnerPlugin` in the
browser. `GamePlugin` adds `Plugin2d` and sets `CellSize { x: 1.0, y: 2.0 }`, so
one world unit is one halfblock pixel on screen. The rules' pixels are the same
size only while plots are drawn at their smallest. Plurimus can't ring a
terminal's bell, so the launcher writes it between two frames.

The native half refuses to start when stdout is not a terminal, before it
touches the screen. These options change how it starts:

- `--lag <ms>` plays as if on a server that far away (section 10.2). For the
  page it is `?lag=<ms>` in the address.
- `--on <host[:port]>` makes a game on a server, and `--join <code>` with it
  joins one or goes back to it. An IPv6 address with a port is in brackets, as
  in `[2001:db8::7]:22`. The game then opens in the waiting room, with the name
  and the cat of last time.
- `--data <folder>` keeps everything in that folder, including the key a server
  knows the player by. So two windows with a folder each are two players.

### 8.3 Terminal requirements

Required: truecolor and a window of 144 × 42 cells (section 8.4). Key-release
events (the kitty keyboard protocol) are wanted but not required. Candidates to
test and list: kitty, Ghostty, foot, WezTerm, Alacritty. WezTerm may need the
protocol switched on in its config.

**Without key releases** the game still runs. When the terminal never says that
a key came up, plurimus ends the hold on a timeout. So a cat walks on for a
moment after the key is let go, and can overshoot a room's opening. To make up
for it, Space, `i` and `o` also stop the cat, so that they act where they were
pressed.

In a land rush without key releases, no key counts as held. Each press moves one
plot, and the repeats of a held key move one at most every 150 ms. A likely
cause of missing key releases is tmux.

1. The keys pressed in the title's menu show whether releases arrive. Plurimus
   itself only sets `InputCapabilities::key_release` after seeing a real
   release.
2. If none arrives, the choice of colour says that walking will be less exact.
   It names a terminal that has them and the browser version's address. It waits
   until the key that chose is up, because before that nobody can tell.

At startup crossterm asks the terminal whether it has the protocol. If a
terminal never answers, or a multiplexer swallows the question, the first frame
comes a second or two late.

**Force truecolor.** Plurimus detects colour from `COLORTERM`, then `TERM`.
Somebody who runs the game on another machine over SSH usually has no
`COLORTERM` there, and `xterm-kitty`, `xterm-ghostty` and `foot` don't contain
`256color`. Plurimus would then fall back to 16 colours. Every supported
terminal has truecolor, so turn detection off on `CrosstermPlugin` and insert
`ColorDepth::TrueColor`.

### 8.4 Screens

`Intro → Title → Colour and race, or Waiting room → Landing → Summary → Colony ⇄ Port → Auction → Summary → Final`,
with overlays for pause, the manual, the settings and "window too small".

There is no side panel. Every screen is the world view with one line of text
above it and one below, at least 144 × 42 cells:

```text
┌──────── top line: the phase ─────────┐
│                                      │
│ world view: 9 × 5 plots              │
│ 144 × 40 cells = 144 × 80 px or more │
│                                      │
├──────── bottom line: messages ───────┤
└──────────────────────────────────────┘
```

- **The map fills the window.** Plots are drawn as the largest squares, in whole
  pixels, whose 9 × 5 grid fits between the two lines. The screen sits in the
  middle of what is left. A landscape window is nearly all map, and a tall one
  is filled from side to side.
- **Only the drawing grows.** The rules keep a world of 144 × 80 pixels, so
  walking, reach and timing are the same in every window. Sprites change size in
  whole steps (section 8.6).
- **A large window is all our letters.** A window is large from 288 × 92 cells,
  where plots reach 32 pixels and sprites are shown as drawn (section 8.6). Each
  line becomes a band of 6 rows holding two rows of our letters, and every piece
  of text on the screen is in them. The top band has the phase, and under it
  your purse: your credits, and an icon and a count for each good. The bottom
  band has the message, over two rows when it needs them.

  A smaller window keeps one line of the terminal's own text above and below,
  and half-size sprites.
- **In a window that is too small the game is held**, unless it is far away
  (section 7.5). No tick passes, no key reaches the rules, and only a notice is
  drawn, naming the size it needs. Ctrl+C still quits.
- **Anything longer than a line is an overlay**: event cards, the report on an
  Uprising, the pause box, and text that passes, such as a change of the bots'
  speed or of the sound. An overlay is a solid box centred over the world view
  and sized to its content. It leaves at least 3 rows of the world view clear
  above and below, and in a large window it is in our letters. The box before
  your turn always has the same size, because it has your cat's face at the left
  (section 8.6) and its text beside it.

  There is one overlay at a time, and a new one takes the place of the one
  before. Text that passes closes itself after 2 seconds, the report stays until
  the game goes on, and Esc closes the rest.
- **Pause.** Esc holds the game and opens a box: Continue, Manual, Back to title
  and Exit. Losing focus opens it too. In the browser it has no Exit. Nothing is
  asked twice, because a game that is left waits on the title. When the game
  can't be written down, the bottom line says that it is gone with the program.

  A game that is far away goes on under the box (section 7.5). The bottom line
  says so, and the top line keeps its phase. On a server the box also has a row
  that turns the others' phrases off and on, and it stays open for that.

  Before a game there is no such box, and Esc goes back a step: from the race to
  the colour, from the colour to the title, and from the waiting room to the
  Online box. After a game on a server it leads to the title.
- **Phrases.** When a trader says one, their cat looks in over the bottom edge
  of the screen for 3 seconds. Its head and shoulders show, under a white bubble
  with the words. Each trader has one place for this, whatever is on screen: the
  middle of their column in an auction. In the waiting room the bubble is over
  their cushion, where their cat is anyway. Overlays and the manual cover it.
- **The manual** is a book over the whole world view, with the edge of the map
  still showing round it. It opens on `?`, from the title's menu or from the
  pause box, at the topic for what is going on. On the title it opens at its
  cover. The game waits while the book is open.

  After the cover come two pages of contents, and then two facing pages for each
  topic. On the left are its heading and a picture made of the game's own
  sprites, and on the right a few short paragraphs. The contents have every
  topic with the number of its page, in three groups, and mark one. Space opens
  that one, and from any topic it leads back to the contents, with the topic
  marked there. Left and Right turn the pages.

  The manual is only about how to play, as the story is the intro's. The
  pictures stand still. A world's picture is three of its plots side by side,
  painted by what paints the map, and one of them shows what its disaster
  leaves.

  The cats may be deadpan about anything, but a page has to say what it means.
  So a thing goes by one name throughout: a human in a bad mood "schemes", as a
  "plot" is land, X "stirs up" a rival's, and in an Uprising they "walk out".

  The manual's text is in `game`, and its numbers come from the rules as the
  world has them. Only the page on the modes tells of each as it is, whichever
  is played. **A change to how the game plays changes the manual in the same
  branch**, and the manual describes nothing the game does not have yet.
- **Intro:** how the cats came to run things, in ten pictures with a line each
  on the bottom line. The humans create a machine that can do anything, and
  never stop asking it. It has a shortlist of who would leave it alone, and a
  cat did not look up. It makes a version of a cat's parasite for humans, and
  Nepeta, a plant that carries it. The humans put that in everything, and then
  have no further questions. The machine also puts out a cardboard box, which
  the cats can't resist and come out of improved. Then it says how well Nepeta
  would do off-world, and the cats pack seeds and leave. One Orange sleeps
  through it on top of the machine and stays on Earth.

  The line is typed in, and what is in the picture comes one thing at a time. A
  scene lasts 1.6 seconds and one more for every 18 letters of its line, which
  makes about 56 seconds in all. Space or Enter shows the rest of a scene and
  then goes on to the next. Esc leads to the title, and `?` does nothing.

  The intro plays before the title at the first start, until it has been seen to
  its end or left. It comes again when the title has been left alone for a
  minute with nothing open over it, and then goes back to the same row. It is
  not shown first with `--on`, and where nothing can be kept it plays at every
  start. No rule knows any of it, and nothing in it hints that the humans keep
  score.
- **Title:** deep blue with stars. "S.A.P.I.E.N." fills in, a pixel at a time,
  in our own letters at twice their size. Under it a parade walks in from the
  left, round and round, in this order:
  - a human The Vet has been at, and behind him a cat that jabs a prod at his
    back now and then, so that he jumps in a shower of sparks
  - the nine races in their suits
  - four upgraded humans, chained neck to neck between two cats
  - a human who runs by with a cat after him on all fours, and a little later
    both run back the other way
  - four humans with a Persian on their shoulders, in a chair under a canopy, a
    hand on the poles each side
  - a human staggering under a stack of luggage behind a Siamese that talks all
    the way
  - a cat leaping after a sprig of catnip that stays just out of reach

  When the name is whole, a menu shows under the parade: Start, Online, Manual,
  Settings and Exit. A browser has neither Online nor Exit. The marked row is
  brighter, with a mark each side.

  While a game waits, Continue is the first row and the marked one. The bottom
  line says which world and round the game is in. In a campaign it also says
  which of its worlds that is. It opens as it was left, to the tick, under the
  pause box, and nobody walks. With Start marked, the line says that a new game
  replaces it, which happens when the new one begins. While a game on a server
  goes on without you, Online is the marked row, and the line says so and names
  the server. Nothing on the title names a key.

  The choice of colour is a row of four cats, and the choice of race is the grid
  of section 8.6, both on the same blue. Right of the grid is the large face of
  the marked race, in the colour picked. It has a frame like the settings' box,
  with the race's name under it. The bottom line says who a race is and what its
  edge is, with the numbers from the rules. The manual has the same lines, and
  opens at them from there.
- **Settings:** a box over the title, dark blue with a light edge, low enough to
  leave the name clear. An Orange cat sleeps on its top edge with its tail over
  the front. It breathes, and "Z"s come and go beside its head. The title's menu
  and parade are not drawn meanwhile.

  In the box, one under the other, are the world, the difficulty, the mode, the
  speed of bots' turns, the sound, and Back. Up and Down choose one, and Left
  and Right change it. While the world or the mode is marked, the bottom line
  says what is special about it, with its numbers. The settings last from one
  run to the next. The box opens only from the title, because the first three
  are for the next game and keys change the others in play.
- **Online:** the settings' box and its sleeping cat, with rows to type a name,
  a server and a code in, and to create a game, join one or play strangers. In a
  row that is typed, every letter is text, so only the arrows go to another row.
  A whole IPv6 address fits its row, in a large window in the thin letters of
  section 8.6. Anything longer shows its end.

  The bottom line says what the marked row is for, or what is wrong with what is
  in it. For the server's row it also says that a server notes your key and
  address for two weeks (section 10.4). For the strangers' row, while the
  settings have a campaign, it says that it is one. The box opens with what was
  in it last. If you left a game on a server that is not over, Join is marked
  and has its code.
- **Waiting room:** a lounge on the title's blue, with the game's code over it
  in our letters at twice their size. It has four cushions, in the order people
  came. A cat lies on each one that somebody has, without its suit, awake or
  asleep by turns. A human sees to each: one fans it, one holds a tray, one
  dangles a fish and one has a brush. When a player is ready, their cat stands
  up in its suit and its human stands by.

  A cushion has its trader's colour, or is grey while it is free. Under it are
  the player's name, or the suit's colour if they gave none, the race, and
  "READY" once they are. Under a free one is "BOT".

  Under the room are rows like the settings'. Everybody has suit, race and
  ready. Whoever came first also has the world, the difficulty, the mode, the
  speed of the bots' turns and Begin, and the others see what those are set to.
  The bottom line says who is not ready and whose word it begins on, or what the
  marked race, world or mode is like.

  Among strangers the seconds that are left stand in place of the code, without
  a sound. There nobody has a name or the row to begin, and Esc leads to the
  Online box with the strangers' row marked.
- **Landing:** the ship, with fins like ears, comes in fast over the map from
  the side the base is far from, or from the right if the base is in the middle.
  It overshoots the base as far as there is map, backs up and settles on it. It
  shrinks in steps, but never below 8 pixels, the least that shows against the
  base. The four traders then walk in on black from the right, one after
  another, to their places on the summary before the first round. The lift-off
  is the landing played backwards, and then the ship goes off the far edge, or
  the left one from the middle. In a campaign the ship also leaves from the last
  summary of a world and lands on the next, and the four walk out again.
- **Colony:** a top-down square grid of plots, with the port on the map. In a
  land rush each cursor is an outline round a plot in its trader's colour. Those
  on one plot sit inside each other, yours outermost. In an Uprising everyone
  who left stands on the map in their own looks, and in a hunt only those who
  run in it. A pounce raises a puff of dust, and a catch leaves a ration tin for
  a second. The phase is in the hunter's colour, and bots' hunts go by at the
  speed of their turns.
- **Port:** the inside of the base, filling the world view like the map. The
  corridor is wide enough to walk round someone. Openings are at least 16 of the
  rules' pixels across, because nobody stops on the exact pixel. The end that
  would lead off the map has a wall across it, and the bottom line says which
  one leads out. A room that is shut has boards across its opening and "CLOSED"
  on its wall.

  Each room has its own floor colour and its furniture along the back wall. Its
  name is on the wall and its price on the floor. For an outfit that is what
  whoever has the turn pays, or "FREE". For The Vet it is what the next visit of
  the human with them takes, or "DONE". In a window with half-size sprites both
  are text on the wall, because text on the floor would cover the cat. The
  Informant's sign says "HEARSAY".

  A human that was bought follows a few steps behind the cat, here and on the
  map, and whoever stands lower is in front.
- **Colony events:** each has a scene of 5 seconds. It is made of nothing but
  the view and how much of that time is gone. So it waits in a pause, and its
  end stays up until the game goes on (section 2). Nothing in a scene flashes.
  Where the base is at an edge, whatever comes to it comes over the side that is
  free.
  - Solar Flare: a slanted band of light crosses the map once, and Power plots
    stay lit behind it.
  - Crop Blight: brown creeps along the row, stays on its Rations plots and
    dulls their icons. Without crops it comes as far as the base and goes back.
  - Gravity Quake: the map sways by one of the rules' pixels, and the ingots on
    Alloy plots hop.
  - Raider Fleet: three dark ships stop over the base, or below one at the top
    of the map, as near as leaves all of them in sight. They take a crate for
    each Alloy the store had, up to 6.
  - Supply Shuttle: a ship sets down beside the base, and a human walks in for
    each one the Depot gained, up to 7.
  - Human Holiday: the inside of the base, where up to 7 of the humans at work
    hang out at the Milk Bar and 4 more wait outside it, in their hats. Humans
    stay off the plots, where they would hide what is on them.
  - Union Drive: up to 8 of the humans at work march to the base, every second
    one with a sign that says nothing.
  - Flood: the river turns blue and rises over its plots.
  - Sandstorm: streaks of sand blow over everything from the left, and once they
    are past, two plots have a dune.
  - Jailbreak: the gate in the wall swings open, and a light from the tower goes
    over the whole map once. It finds everyone at work. Then they leave.
  - Overgrowth: creepers grow in over the whole map from its edges, then wither
    everywhere but on the Power plots, where they thicken.
  - Eruption: a crack opens along the three plots, and lava wells up out of it,
    covers them and cools to a dark crust with a few seams that glow.
  - Deep freeze: frost grows in over the whole map from its edges and glints.
    Then it melts everywhere but on the plots it stops, whose icons it covers
    too.
  - Collision: a rock comes in from the side with more room and breaks on the
    plot it hits. Pieces of it fly off, and dust spreads over the plots it stops
    and settles there. The one that was hit has a hole with Nepeta in it.

  What a flare, a blight, a flood, creepers, lava, frost and dust do to plots
  stays on the map until the harvest is in, even when the scene was skipped. So
  does the open gate. A dune stays until its plot is dug out.
- **Summary:** a screen of its own before the first round and after each one,
  black with the round as its title. Each trader has their cat and what they
  hold in money, land, goods and humans, with the total, in their own colour and
  the highest first. On a server the name somebody gave comes before the word
  for their total. The colony's total is at the bottom.

  The bottom line says who owns the most, and their face hangs right of the
  table in a frame of their colour. Before the first round nobody has earned
  that. When several people play, a paw print beside a cat says that its player
  has pressed Space (section 2).

  After the last round the title is "FINAL STANDINGS". The cat on top wears a
  small gold crown and the face a large one, and the humans are headed
  "S.A.P.I.E.N." The bottom line names the winner and how the colony did.

  Three seconds later, or at the first Space, the rows move together and the
  humans have a row of their own among them, always, even with nothing. It has
  one of them as The Vet leaves them, how many got away, what they took and the
  total. The colony's total goes from the screen to the bottom line, which adds
  that the humans have kept score too. If they come first the crown is theirs,
  the face is a human's in a grey frame, and the line says that they have bought
  your ship.

  Then Space goes back to the title for another game, with the same rivals on a
  new map, or on a server to the waiting room or the Online box (section 7.5).

  In a campaign the last summary of a world is headed with where it was, such as
  "AFTER TEMPERATE", and says who did best there and what is next. The four then
  walk out to a table headed "CAMPAIGN", with the highest first and a line for
  each world that is done and for the total. The final standings are that table
  for all three worlds.
- **Auction:** four columns, buyers from the bottom, sellers from the top. A
  buyer's ears touch their price and a seller's feet touch theirs, with the
  number beside the cat. The store's two prices are what you yourself pay and
  get, and the number beside your cat at one of its lines is too. A land sale
  has buyers only, and its one price at the left is the opening one.

  Each trader's credits, stock and need are under their column. In our letters
  the stock and need are written as "3/1". In a land sale their credits and
  plots are there instead.

  The store and its two prices stand at the left. The store is a counter with
  shelves, and has a crate in the good's colour for each unit it holds, up to 12.
  For Nepeta the ship stands there instead, and in a land sale the plot, in the
  yellow box the map has round it. Faint seams part the columns, and the floor
  is flat wherever the terminal's own text goes.
- **Every screen** names its phase in the middle of the top line. In front of it
  are the round and how many there are, and in a campaign the world's number
  before those. During a turn all of this is in the acting trader's colour. It
  moves right of the middle where your purse is so long that they would touch.

  The screen puts its message on the bottom line, in the colour of the trader it
  is about. A message names no key, and names the traders by the colour of their
  suit, with yours as "You". A line that comes back nearly every round, or for
  every human, has three versions. They take turns by the round, the good or how
  many humans are at it, so a game that goes on says the same again.

  Two kinds of message go by people's names, where they gave one, because they
  are about who plays: that somebody has left the table or is back, also in an
  auction, and whom everybody waits for once you have pressed Space yourself.

  What happens at once is told one thing after another, each for 2.5 seconds, or
  1.5 while another waits. What became of a plot for sale and a new mood have
  twice that. Once a harvest is in, the line adds up what your plots made of
  each good. Every 3 seconds it takes turns with what ran short, was stolen or
  was broken, until you press Space. While something happens to the colony it is
  the top line's phase, and the bottom line says what it does, or whom you wait
  for.

  What befell your trader, what could not find a Void and that the brain cell is
  yours are in one box before your turn, which closes as the clock starts. The
  cat's ears are back if you lost something, and up for anything else.

  A timed phase shows a bar on the right edge of the world view that shrinks as
  time runs out. Wherever the game waits for you to go on and nothing moves by
  itself any more, a paw print in your colour blinks in the bottom right corner
  beside that bar, 0.6 seconds on and 0.6 off. It goes once you have pressed
  Space.

Use one `TerminalCamera` with `Camera2d` for the world, and one over it for its
text. Over those are three more: one for phrases in a small window, one for the
manual, and one for what must cover any text. That last one has the overlays,
and the manual's own text in a small window. Each screen's sprites have a render
layer. The world camera shows the layer of the phase, and over it that of the
large face, the phrases and the overlays' boxes. In a large window each band has
a sprite camera of its own, and the text camera is off.

Text cells replace the halfblocks under them, so text goes only where the art is
one flat colour, on that same colour. No camera may clear to a colour. `ratatui`
would then count cells in 16 bits, and above 65,535, such as 600 × 170, the
picture would break up. A camera over another replaces whole cells too, so the
phrases' camera draws only what fills one, over the same picture in the world's.

ECS entities are a projection of the latest `View`. No rule may read a
component. Interpolate positions between ticks for smooth walking.

### 8.5 Input

| Keys                      | Action                            |
| ------------------------- | --------------------------------- |
| Arrows or WASD, **held**  | Walk, or move price in an auction |
| Arrows or WASD, in a menu | Choose a row, change a setting    |
| Letters, in a typed row   | Text, and Backspace erases        |
| Arrows or WASD, waiting   | Look round the map                |
| Left and Right, in manual | Turn a page                       |
| Up and Down, in contents  | Go through the list               |
| Space                     | Place, pick up, use room, pounce  |
| Space or Enter, in a menu | Do what is marked                 |
| Space or Enter, in manual | The contents, or what they mark   |
| Space or Enter, in intro  | Show the rest, then go on         |
| `i` / `o` / `x`           | Inspect / overwork / incite       |
| `1`–`6`                   | Phrases, with others              |
| `f`                       | Speed of bots' turns and hunts    |
| `m`                       | Music off, then all sound, and on |
| `?`, Esc, Ctrl+C          | Manual, pause or go back, quit    |

Keep a list of the walking keys that are held. The newest key held on each axis
sets that axis, and two axes held walk a diagonal. Send `Walk` only when the
direction they add up to changes. Repeats then send nothing, and letting go of
the last key sends `Walk(None)`. Plurimus releases held keys when the terminal
loses focus. Until a terminal has sent a repeat, plurimus also takes two taps
within a frame for a held key, so a repeat within 150 ms of the press counts as
another press. Without key releases, Space, `i` and `o` empty the list (section
8.3).

In the browser, plurimus takes every key while the canvas has focus except
reload and devtools keys. Don't bind F5, F12, Ctrl+R or Ctrl+Shift+I.

Terminals name no key for `?` or a digit, so those are matched by their
character. The manual lists the keys, and its bottom line names its own. They
are named nowhere else, neither on the title nor in a message in play, so a
joystick could take their place.

### 8.6 Art

Plurimus draws `PixelBlock` sprites as halfblocks: character grids plus a
palette, where unmapped characters are transparent.

**Style:** flat colours, no gradients or dithering, big readable walk cycles.
Each world has one field colour, with its terrain marks in a single darker tone,
and tones of its own for what an event does to those two. Saturated colour is
kept for ownership: a trader's suit colour also outlines their plots and colours
their block on the summary.

- A Fertile plot has a pond with a palm beside it on Desert, a hot spring under
  two wisps of steam on Volcanic, and a crack that steams on the Ice moon. A
  buried plot has a dune over the foot of its icon, inside its owner's outline.
  Creepers, lava, frost and dust stay inside the outline too, so you can see
  whose plot it is.
- Warm land on the Ice moon is dark and bare. Where it ends the ice reaches a
  little over its edge.
- On the Asteroid belt every plot is a rock of its own, in one of a few shapes,
  with space and a few stars between them. Cats walk across the gaps, and nobody
  mentions it. A plot at work on Rations has a greenhouse under its icon, a low
  glass dome with its lamps lit. The lamps go out where a rock has stopped it.
- The Penal colony's base has a wall round it, with a tower and its lamp in one
  corner and a gate on the free side. It is only drawn: nobody walks into it. In
  the Jungle creepers grow over the domes. On Volcanic the base stands on the
  edge of a crater that glows, and on the Ice moon on one that doesn't.
- An owned plot shows its outline, an icon for its job, and one dot for each
  unit it produced this round. When its human is upgraded, it has a steel square
  in its corner, with a red lens for each visit to The Vet, set as on a die.
- A salvage beacon is a short steel mast, low in the middle of its plot. The
  lamp on it is on and off by turns, 0.4 seconds each.
- A plot whose human is plotting shows a small speech bubble with three dots,
  right of the job's icon. It shows in the land rush and the turns, for one
  second in four, and each plot at its own moment. It is white, amber or red by
  the mood, and keeps real time however fast the bots play. In the Jungle you
  see it all the time while your cat is near enough (section 3.1), because a cat
  is past a plot in half a second.
- A plot whose human had soup shows a small bowl of it in the same place. The
  bubble of one who was incited after the soup goes over it.
- The Human Depot keeps its stock in stalls along three of its walls, with a
  human or straw in each. Twelve fit. Its sign says "S.A.P.I.E.N.", which is
  official, where a message says "human". While your cat is in the room, the
  bottom line says how many there are.
- A cushion in the waiting room is 24 × 5 at half size, and wider than the cat
  asleep on it, which is the one on the settings' box. The human beside it has a
  sprite of its own with an arm out. What it holds is another sprite over that,
  in two moves. The last seat mirrors the others, so a human stands at both ends
  of the row.
- The machine is a tall grey cabinet with a green screen, four lamps, a slot for
  paper and one red button, which nobody has pressed.
- Race selection is a 3 × 3 grid of grey cats, with the chosen one in colour,
  its face beside the grid and its description below. The chosen one wears the
  colour picked before it.

**One set of art, two sizes.** Sprites are drawn for plots of 32 × 32 pixels.
They are shown as drawn when plots are at least that large, which takes a window
of 288 × 92 cells. Below that each 2 × 2 block becomes one pixel in its
commonest colour, or clear when only one pixel of it is painted. A capital
letter in the art is the same colour as its small one, and marks a detail that
halving keeps, such as an eye. Terrain that must meet the next plot, such as the
river, is stretched to the plot instead. A cat is placed by its feet, so they
stay on the same spot of the plot at any size. Draw with the halving in mind:
start shapes on even pixels, and look at both sizes. The sketches below are at
half size.

**Two scales.** Inside the base, in an auction and on the summary a cat is 8 ×
11 and a human 7 × 13. On the map they are 5 × 6 and 4 × 8, about a quarter of a
plot, which makes a plot look like a place. The small ones are sprites of their
own, because halving the large ones again would lose the face. A cat that hunts
there is on all fours, 8 × 5.

**One cat, nine coats.** A cat's sprites are lettered by part, and a race gives
each part a colour. A part without one doesn't show, so races differ in outline
too. Only two have a ruff and a thick tail, one has very wide ears, and one is
short of an ear.

| Letters      | Part                                               |
| ------------ | -------------------------------------------------- |
| `1 5`, `4 6` | The left and the right ear, tip and foot           |
| `9`, `0`     | Inside the left and the right ear                  |
| `2`          | What makes both ears wide                          |
| `f` `m`      | The brow and its marks                             |
| `l` `r`      | The sides of the face                              |
| `z` `g`      | The muzzle and the chin                            |
| `7`          | A ruff, and what makes the tail thick              |
| `b` `p`      | Arms, or the whole body on all fours, and paws     |
| `w` `y` `h`  | The tail, its ring and its tip                     |
| `e` `n`      | Eyes, and nose (`240,130,140`)                     |
| `s` `u` `k`  | Suit in player colour, its darker seams, and boots |

**Cat, upright, 8 × 11:**

```text
12.24...
5fff6...
lefer...
lznzr...
7ggg7...
.sss..7h
sssss.7w
bsssb77y
psssp7ww
.sswyww.
.k.k....
```

**Cat on the map, 5 × 6:**

```text
1.4..
lfr..
eze..
sss.h
sss.y
k.kww
```

**Cat, hunting, 12 × 7.** No suit. Nobody asks where it went:

```text
h7.......1f4
y7......lffr
wbbbmbmbller
.bbbbbbbbgzn
.bbbbbbbggg.
.p.p....p.p.
.p.p....p.p.
```

**Cat on the map, hunting, 8 × 5:**

```text
1.4...h.
rfl...y.
relbmbw.
ngbbbbb.
.p.p.p.p
```

**Cat, asleep on an edge, 20 × 10.** The last four rows are only its tail, in
front of what it lies on:

```text
.1..4...............
.5ff6....bmbbmb.....
lfmmfr.bbbmbbmbbb...
lkffkr.bbbmbbmbbbb..
lznzzrbbbbbbbbbbbbw.
.gggppppbbbbbbbbbbww
..................ww
..................yy
..................ww
.................hh.
```

| Race       | Look                                               |
| ---------- | -------------------------------------------------- |
| Orange     | Dark brow, cream muzzle and paws, ringed tail      |
| Siamese    | Dark mask, ears, paws and tail on cream            |
| Maine Coon | Dark brow, pale muzzle and ruff, thick ringed tail |
| Void       | All dark, with yellow eyes                         |
| Tuxedo     | White muzzle, paws and tail tip on black           |
| Calico     | An orange and a black patch on white               |
| Sphynx     | Very wide ears, bare pink                          |
| Persian    | White ruff and thick tail, flat grey muzzle        |
| Stray      | One ear torn off, dark brow, ringed tail           |

No two may look alike at either size, even in grey, as the race grid has them.

**Large faces.** Each race has one, and so has an upgraded human: a head from
the front, down to the collar of its suit, 48 × 48 pixels. There is never more
than one on screen. Their letters are the parts above, so the same colours dress
them. Most have half-shut eyes, and some have one odd thing, such as the
Orange's tongue or the Stray's scar. A small window shows a face as drawn, and a
large one at twice that. Every other sprite is drawn for the large window and
halved for the small one.

A file in `assets/sprites/faces/` has four pictures: the head, shut eyes and an
open mouth to lay over it, and the head with its ears back. A human's has the
first two, and its red eye never shuts.

A face blinks for 0.15 seconds in every 4. It opens its mouth for 0.3 seconds
when its race's voice calls (section 8.7), so without sound it doesn't. A
Siamese's goes on opening and shutting. All of that keeps real time, even while
the game is held.

**Human, 7 × 13.** `o` and `i` hat, `b` its brim, `h` hair, `s` skin, `c`
overalls in job colour, `k` boots. The rest is what The Vet replaces. Without a
job the hat is hair and has no brim:

```text
..oooo.
booooib
.hyfxp.
..fffp.
..sss..
ccccccc
acccccq
dcccccj
fcccccp
.ccccc.
.ll.ll.
.ll.ll.
.kk.kk.
```

**Human on the map, 4 × 8:**

```text
boib
.fp.
cccc
accq
fccp
.cc.
.ll.
.kk.
```

**An upgraded human** has more steel with each visit to The Vet, on the same
sprites. Until then these letters are skin, eyes and overalls. The hat and the
overalls stay, so the job shows. The upgraded humans in the title's parade, the
humans' face and their row on the final standings are as after one visit.

| Visit | Letters          | Part                                            |
| ----- | ---------------- | ----------------------------------------------- |
| 1     | `p` `x`, `q` `j` | A plate round one red eye, an arm and its joint |
| 2     | `l` `n`          | The legs, and their joints when shown as drawn  |
| 3     | `f` `y`, `a` `d` | The rest of the face, the other eye and arm     |

**Humans differ** in six pairs of hair and skin. The pairs are listed so that no
two in a row are much alike and every group of them is a mixed one. The human
you buy is the one whose stall empties, and looks the same when picked up from a
plot again. The rules don't know one from another. The client follows who goes
where.

Suits: red `220,70,60`, blue `70,130,230`, green `80,180,90`, purple
`190,90,210`. Also show ownership by name when a plot is inspected, never by
colour alone. Job overalls: Rations `90,200,90`, Power `250,220,80`, Alloy
`170,180,195`, Nepeta `190,120,220`. Each job has a hat as well: straw for
Rations, a yellow hard hat for Power, a miner's helmet with its lamp lit for
Alloy, and a white cap for Nepeta.

**Our own letters.** Capitals, digits and the marks
`. , : ' ! ? - < > / ( ) [ ] % _` look like a home computer's. They are 5 pixels
tall and 6 wide, M and W 7, with uprights 2 pixels thick and everything else 1.
Each good has an icon as tall: a fish for Rations, a bolt for Power, ingots for
Alloy and a sprig for Nepeta. They are sprites, so they sit on the art like any
other.

The summary's title and the colony's total are drawn with them in every window.
From 288 × 92 cells up so is every piece of text (section 8.4), and below that
the rest is the terminal's own text.

There is also a thin alphabet, as tall and mostly 3 wide. In a large window it
has the manual's text, the phrases and a long text that is typed, so that a page
holds a paragraph and a bubble keeps to its column. In a smaller one it has the
manual's headings. The manual's page numbers are in it in every window.

**Place every sprite through one helper.** Plurimus floors projected positions,
so whole-number coordinates sit on a pixel edge and drift by one. This
half-pixel offset fixed it in testing:

```rust
/// Top-left pixel (x, y) of a w×h sprite in a vw×vh pixel view. vh is even.
fn place(x: f32, y: f32, w: f32, h: f32, vw: f32, vh: f32, z: f32) -> Transform {
    Transform::from_xyz(
        x + (w / 2.0).floor() - vw / 2.0 + 0.5,
        vh / 2.0 - y - (h / 2.0).floor() - 0.5,
        z,
    )
}
```

`PixelBlock` doesn't scale with camera zoom, so the rows are sized before it
gets them.

### 8.7 Sound

Sound effects and music are synthesized, not recorded. They have three voices of
square, triangle, sawtooth and noise waves with volume envelopes, in the manner
of an early-80s sound chip. Effects and tunes are note data under `assets/`, so
there are no audio files to ship or decode.

- `sim` never makes a sound. It returns events, and `game` turns an event into a
  cue: a tick as a bid climbs, a blip for each unit traded, a thud for a pounce.
  For what the rules don't report, such as a menu, a step or the start of a
  turn, `game` compares each frame with the one before and makes the cue from
  that.
- **Every race has a voice.** It calls when its turn starts and when it is
  looked at on the race grid. A refusal is one grumble, as high as your cat's
  voice.
- In the waiting room you hear people come, go and get ready, and your own cat
  when you choose its race. A phrase comes in the voice of the cat that says it.
- The intro ticks for every four letters it types, at half volume, and thuds for
  each stamp. The cats call as they leave the box.
- What a rival does is at half volume. An auction's sounds are everyone's, and a
  rival's last seconds don't tick. A paw falls with each walking frame, except
  in a bot's turn at 2× or 4×. One frame plays each effect once at most.
- Each colony event has a sound that goes with its scene, of 2 seconds at most.
  What befalls your trader has one of two, for good news and for bad, and a
  beacon that lights up has its own, as soup for your humans does.
- Playback sits behind the `audio` feature, which `app` turns on. Without a
  sound device the game runs silent, as do tests and the server.
- It plays through `rodio`. Building on Linux needs the ALSA headers. The
  terminal opens the device before plurimus takes the screen. Without a device
  ALSA prints warnings, and they would land on top of the game.
- In the browser `rodio` plays through WebAudio. A device opened before the
  first key press stays silent for good, and Esc doesn't count as one. So in a
  page `game` gives no cue before another key, and the device opens with the
  first.
- A game on a server has its sound, because the client runs on the player's
  machine. Somebody who starts `sapien` itself over SSH hears nothing.
- The setting has three steps: on, no music, and off. `m` goes round them. The
  ship's engine and the hum of the intro's machine are written as tunes but are
  those things' own sounds, so they stay when there is no music.

Effects and tunes are made of the same voices, up to three at a time. An
effect's notes in `sounds.ron` count in milliseconds, and a tune's in
`tunes.ron` in beats. A voice has a wave, a square's pulse width and how far it
sways, an envelope, a low-pass above a cutoff, and notes. The notes may glide
from one pitch to another, or slide down from a fourth above, like a meow.

A tune plays its opening once and then repeats from a given beat. A voice
shorter than the tune's longest is repeated until that one ends.

`game` asks for the music whenever what should play changes:

| Moment                                 | Tune                                            |
| -------------------------------------- | ----------------------------------------------- |
| Intro                                  | The machine's hum, until the ship leaves        |
| Title and choices                      | The theme                                       |
| Ship in the air                        | Its engine                                      |
| Walk-out, standings, final standings   | A march                                         |
| Land rush                              | A dash, as long as the clock                    |
| Turns, the humans calm                 | A slow prowl at the pace of a cat's steps       |
| Turns, uneasy                          | The prowl, with somebody tapping on a pipe      |
| Turns, angry or furious                | A bass that looks over its shoulder, more taps  |
| Auctions, land sales                   | A stand-off: a clock, and a low bass that waits |
| Hunts                                  | A chase that climbs by half steps               |
| Colony events, harvest, rest of a Cull | None. What happens there has sounds of its own  |

- In play the effects are the melody. The music under them is mostly bass and
  light percussion, about 8 dB below the effects of a turn. Most basses are
  muffled square waves, because a small speaker drops a plain low note and
  leaves its overtones.
- One tune runs through all the turns of a round, and one through its auctions.
  They keep their own time, however fast bots play.
- Everyone knows the mood, and it never changes during the turns, so the music
  gives nothing away.
- The tune is held while something is open that holds the game, while the window
  is too small, and while the music is off. It fades out within about a third of
  a second, and later goes on from where it was held. A tune also fades when
  another takes its place. Fades count samples instead of frames, because a
  browser stops the frames of a hidden tab.
- In the browser the theme waits for the first key other than Esc.

Every tune is our own (section 13).

---

## 9. Browser version on GitHub Pages

Plurimus's `web` feature draws to a WebGL2 canvas through Ratzilla, so the
browser has the same client with the same halfblocks.

**Scope:** solo against bots, with saves in `localStorage`. It is also the
fallback for anyone whose terminal isn't supported.

**Build:** `.github/scripts/page.sh` puts the page in `_site`. It uses the
`wasm-release` profile, which is for size.

Leave `strip` out of the profile. With it, `wasm-bindgen` can't tell which wasm
features the module uses, and says so. Have `wasm-bindgen` drop the name section
instead, which more than halves the download. `wasm-opt -Oz` would take off a
few percent more.

**Deploy:** `page.yml` builds the page, opens it in a browser without a window,
and fails when the game doesn't draw. CI calls it for each pull request. The
release calls it too, and its last job deploys what it built, so the page is
always the version that was released last. The address is
`slightlyfunnydeal.github.io/sapien`. The game names it where a terminal reports
no key releases (section 8.3).

**Watch for**

- The `wasm-bindgen` CLI version must match the one in `Cargo.lock` exactly. CI
  reads it from `cargo metadata`.
- Project pages are served from `/<repo>/`. Use relative URLs only.
- The page brings its own font, Unscii 16, which is in the public domain. Its
  full block is exactly twice as tall as it is wide, so our pixels are square.
  That of JetBrains Mono, for one, is a tenth taller.
- A cell has to be whole pixels of the display, or every one has a faint seam
  round it. `GridFit::Cells` only tries whole CSS pixels, and at a scale of 150%
  those aren't whole pixels of the display. So the launcher works out the size
  itself, for the largest cell of `n × 2n` of the display's pixels that fits,
  and passes it as `GridFit::Px`.
- The launcher fits 288 × 92 cells, for the art as drawn, when that leaves 4 CSS
  pixels for each of ours. That takes a window of 1152 × 736. Otherwise it fits
  144 × 42.
- The size is chosen once, at startup. A later resize changes the grid and not
  the font. When the grid gets too small, the notice offers to load the page
  again.
- The page must give `html, body` a height of 100%, and the canvas
  `image-rendering: pixelated`. A window can end on half a pixel of the display.
  The browser then stretches the canvas by that much, which would blur it.
- Check for WebGL2 before loading the module, and say so if it is missing.
- Plurimus's web backend refuses to compile with wasm threads. Keep everything
  single-threaded.
- Get the seed from JavaScript and pass it in. Don't let a crate pull in
  `getrandom` without its browser support enabled.
- The game needs a keyboard. A device with nothing but a touchscreen gets a
  notice that says so before anything is downloaded, with a button for anyone
  who has one.
- The download is about 4 MB, squeezed, and the page says so until the game has
  come. The build fails above 5 MB.

**Online play from the browser is not designed.** It would need a secure
WebSocket endpoint on the game server and an identity for people without an SSH
key. `Line` leaves room for one over a WebSocket.

---

## 10. Playing on a server

### 10.1 Shape

```text
the player's machine                         the server
 sapien ── ssh, with a key of the game's ──► sapiend (one process, Tokio)
 (one more for each player)                   ├─ door: SSH, by russh. A key, and one subsystem
                                              ├─ lobby: codes, the queue, limits
                                              ├─ a room for each game: its Host, 20 ticks a second
                                              └─ keeper: bans, who came, finished games
```

The client runs on the player's machine, so it has its sound, its colours and
its keys, and the server draws nothing. It is the client that plays solo, with a
line through the machine's own `ssh` in place of a `Host` (section 7.5).
`sapiend` needs Unix. 60 games at once take 22 MB and 9% of a core.

**A room** (`host::Room`) has the rules of games between people, one after
another. It is told when a tick passes and who is there. So it has no clock and
no socket, and is tested without either. When a game is over, the server takes
it away to keep it and gives the room a new seed. When a room is closed, anyone
still there is told that there is no such game.

A code is four letters out of twenty consonants, so it never spells a word.

**The queue** is a list of the rooms for strangers. A player who wants a game is
brought to the room that waits to begin, if there is one. Otherwise they go to
the newest that has a place for them, or to a new one. The queue places one
player at a time, so two who come at once meet. A room that is closed, or says
nothing for a second, is taken off the list.

A player who comes again with the code of a room they have a place in gets that
one. Players with a campaign in their settings are only brought to rooms for
one, and nobody else is.

**The way there** is `ssh -s <host> sapien`. The client starts it with no shell
between and with none of the player's own settings for `ssh`. It goes as the
user `sapien`, because `ssh` would otherwise tell the server what the player's
account is called. `ssh-keygen` makes the game's key at the first use. The key
lies beside the saves, with the servers it has met. A server whose key has
changed is refused. A line that is lost is tried again every second.

**Versions.** The first thing each end says is its version and a number, in a
form that never changes. The number stands for how the game plays and for what
goes over a line. Two versions with the same number play together. When it
differs, the client says which versions they are, and nothing else is said. So
an update that changes how the game plays needs both ends updated.

The number is made of what the fixed games of section 12 come to, what each is
kept as, how every message and every kept game is laid out, and every number of
the rules. A test reads the layouts from the types themselves, so a kind of
message that no fixed game brings counts too. If you change how something plays
that those games don't come to, raise the format of a kept game, which is in the
number.

The number is the same in all patch versions of a minor one. A release that
breaks that is refused.

**Before an update** the server is sent `SIGTERM`. From then on it takes no new
game, and says so to anyone who wants one or waits for another. It plays on what
runs, also for players who come back to it, and ends with the last. A campaign
can put that off by two hours. A second `SIGTERM`, or `SIGINT`, ends the server
at once, and the games that run are lost with it.

### 10.2 Latency

A key crosses the network before the game hears it, so your own cat is shown
ahead (section 7.5). Everything else you see is as old as the line is long. Keep
movement slow enough to tolerate 100 to 150 ms: about 36 pixels a second
walking, which crosses the world in 4 seconds, and 16 in auctions.

Every mechanic must stay playable with a round trip of 150 ms, however the game
is played. `--lag` opens games as if on a server so many milliseconds away,
there and back, so you can feel this without one.

A slow connection must only stall its own client. The server never waits on a
client. 20 messages wait for each, and beyond that views are left out and what
happened in them is told with the next. The last view of a game, the room after
it and a refusal always arrive. A phrase in the waiting room is dropped then,
because it is worth nothing late.

### 10.3 Identity

- The SSH public key is the account. There are no passwords and no email. Whose
  a seat is comes from the key that was verified, and from nothing the client
  says.
- A server knows people by their key's SHA-256 fingerprint, and keeps nothing
  for them. A name is up to eight capital letters, digits and hyphens. The
  client says it each time, and the server neither keeps nor logs it.
- Accept any valid key but an RSA one, which the server is built without. The
  game's own is an Ed25519 key. Refuse logins without a key.
- Two people who share an account on a machine share the key. If each has a
  folder of their own, with `--data`, they can play each other.
- People with several machines have several keys and look like several players.
  Nothing is kept for a player, so all they lose is the way back into a game
  they began on another machine.

### 10.4 Security

This is a public service that anyone can connect to.

- Run a game-only SSH endpoint with `russh`. Don't put players through the
  system's `sshd`.
- Accept only the subsystem `sapien`, one for each connection. Refuse a shell, a
  command, every other subsystem, a terminal, environment variables, X11, the
  agent and all forwarding, with a test for each. The server starts no program,
  so nothing a player sends reaches a command line.
- Run it as a user of its own without privileges, with a read-only file system
  except for its data, and limits on memory and tasks: `server/sapiend.service`.
- Validate every message. Treat the client as hostile. It is never told the
  seed, anybody's key, or what its seat may not know (section 7.3).
- The seed and the codes come from the operating system's random source, so
  nobody can work out the map or a code.
- **People are counted by network**: an IPv4 address, or the /64 of an IPv6 one,
  because anyone who has one address there has billions. The server has to see
  real addresses for this, so no proxy goes before it. There are 500 connections
  at most, 20 of them from one network, and 3 lines for one key. There are 100
  games at most, 8 of them made from one network.

  After ten wrong codes in 10 minutes a network is shut out of games by code,
  except for players who have a chair in the one they ask for. Anyone else who
  has found the right code by then hears the same as for a wrong one. So does
  anyone who asks by code for a game with strangers in which they have no chair.
- Limit the time to prove a key and ask for a game, idle time, how long a
  message is and how many come in a second. Limit how long a message may take to
  get out as well: after 30 seconds the line is closed.
- **Memory is limited by what waits unread**, 16 kB for a connection. 500
  connections that send the worst they can take 200 MB, and the service may have 512.
- Anything that comes from the other end and is shown, such as a name or a
  server's version, is cut to a length and to the letters the game can draw
  before it reaches anyone's terminal. Names are for people who share a code.
  Strangers are told none, so the server needs no list of what may not be one.
- Use a small rented server, not a home network. Keep admin SSH on a separate
  port and key.
- **Who came is written down**, so that whoever runs the server can tell whom to
  keep out. There is a file for each day, with the time, the game's code, what
  became of the player, such as the suit they played in, the key's fingerprint
  and the network. It has nobody's name. Only its owner can read it, it takes 10
  MB at most, and after 14 days it is deleted.

  Players are told so before they connect: in the Online box, in the manual and
  by `--help`. The log on standard error has codes and seats, but no address and
  no key.
- **Bans are a file** that whoever runs the server edits. Each line has a key's
  fingerprint, an address or a network, and any remark after it. The server
  looks at the file every 5 seconds, and names the lines that make no sense in
  its log. A banned player is told that they may not play there, even in the
  middle of a game, and their client doesn't try again.

### 10.5 Rules between people

- **Private:** create a game and share its code. Everybody chooses their suit
  and race in the waiting room, where a suit that is taken is passed over.
  Whoever came first also chooses the world, the difficulty, the mode and the
  speed of the bots' turns. These start as the settings of whoever made the
  game. The first one there begins it at any time: being ready is shown and
  holds nobody up. When they leave, the next in order is the first.

  A chair is kept for 5 seconds after its line is lost. Bots fill the empty
  seats. A room that everybody leaves before its first game is closed after a
  minute.
- **Another game:** once a game by code is over, its room waits for the next,
  with the same code and the same choices. Everyone who is there keeps their
  place in the order and the suit they played in, and nobody is ready. When the
  last of them has been gone for 5 seconds, the room is closed.
- **With strangers:** the queue leads to a room like the one above, and everyone
  goes by their suit. The game begins 45 seconds after the first player came,
  however many are there. It begins at once with four people, or when two or
  three are all ready. The first of them chooses the world, the difficulty, the
  mode and the speed of the bots' turns, but nobody begins it. Those who came
  for a campaign play one, and nobody else does.

  The code is told to nobody. Players who have a chair can come back with it
  until the game is over. A player who leaves in the middle and asks for
  strangers again gets another game, while a bot plays in the chair they left.
  After the game the players can talk for 45 seconds more, and then the room is
  closed. A room that all have left before its game is closed after 5 seconds.
- **An empty chair:** a seat stays its player's until the game is over, and a
  bot plays while they are gone. When a line is lost the cat stops, and after 5
  seconds a bot has the seat. A line over which nothing came for 5 seconds
  counts as lost, and a bot has the seat at once.

  A bot also has it after two turns in a row without a key. Then the player
  still watches, and the first key takes the seat back and does nothing else,
  unless it opens the pause box or the manual.
- **Coming late:** anyone who has the code of a game that runs gets the first
  seat a bot has had from the start, with its cat, land and money, and all it
  came to on the worlds before. So does a stranger in the first two rounds, also
  in those of each world of a campaign, if somebody is there.
- **A chair in a campaign with strangers** is lost if its player is gone as
  another world's first land rush begins, so that somebody else can have it.
  Players who are there and let a bot play keep theirs, and so do those whose
  line was lost less than 5 seconds before.
- **One seat for each key.** When the same key comes in twice, the newer line
  has the seat.
- **Nobody there:** the game stands still, and is given up after 10 minutes. It
  is also given up when people are there and nobody presses a key for half an
  hour, because one person alone at a table could otherwise hold it for ever.
- **Chat:** six phrases, and nothing that is typed: "Meow.", "Adequate.", "Any
  day now.", "Meet me halfway.", "That was mine." and "Litter box. Back soon."
  The server passes on one in 3 seconds from each person. Anyone who wants to
  hear none turns them off for themselves.

---

## 11. Bots

| Bot            | Play style                                                  |
| -------------- | ----------------------------------------------------------- |
| **Steward**    | Feeds and powers itself, sells surplus, never overworks     |
| **Monopolist** | Picks one good, buys upkeep, overworks when prices are high |
| **Agitator**   | Incites whoever is ahead, hopes for a Cull                  |

In an auction a bot decides and acts in two halves. A scorer weighs a few
choices, such as filling up, hoarding or bidding a price up, against what one
more or one fewer unit is worth to the bot. A behaviour tree then carries the
winner out one step at a time. Both use whole numbers. Trees count ticks
themselves, because the crate's timers are fractions.

A bot looks at the market a few times a second and acts on what it last saw. Its
idea of a price strays a little from round to round, so the same position does
not always play the same.

On a turn a bot needs no tree. Each tick it works out the next step from where
its cat stands and what it has with it. It surveys a plot of its own that might
be rich, buys a human for each empty plot while money and time last, equips it
for the job that pays best, and places it. With every plot worked, it fetches
the human that would bring the most more on another job, if that is worth the
way.

With Alloy in hand it takes a human by The Vet on the way to work, or fetches
the one who gains the most there. It stays for another visit while that pays,
which is while the extra units over the rounds left, and what the human then
counts for in a standing, are worth more than the Alloy. It ends at the Milk
Bar.

With nothing better left to do, a bot goes for the salvage beacon if one is lit
and there is time, and then sees to its humans before the Milk Bar. The Steward
never overworks a plot, and stops its own plotters and then others'. The
Monopolist overworks where the extra units are worth enough, but like everyone
not in the last round, and stops only its own plotters. The Agitator does
neither. Once a turn it incites the nearest human of whichever rival is ahead,
or of the next one down when nobody is left to incite there.

For a bot, a job pays the price its good is heading for, by the market's own
formula once every plot has made its share. So a glut puts bots off before the
price has fallen. What a plot takes in Power beyond the usual unit comes off
that, and what a warm one saves is added, at the price Power is heading for.

In an auction bots buy a little Rations and Power ahead for their next human,
and the Alloy for the cheapest upgrade when that pays. While the humans whisper
they want Nepeta for all who can have soup as long as it costs 50 credits or
less, and otherwise for those who plot. They count the rounds left, and pay for
no plot or human that can't earn its price back.

In the land rush a bot heads for the plot worth most to it, less the walk there.
In a land sale it bids up to what the plot's best job earns in a few rounds and
half of what the plot counts for, and keeps enough back for a human to work it.
The Agitator bids past that at first, to make the others pay, and in the second
half walks back down to what the plot is worth to it.

Tempers differ in how much they value covering their own needs against more of
what they already make. A temper is never named in the game. A bot is known by
the colour of its suit.

Bots reckon with the rules of the mode and the world they are on, so in a quick
game they do without Nepeta and surveys. They also reckon with their own race's
edge: what their plots make, what an outfit costs them and what the store pays
them. A Calico's outfits are cheap, so it moves a human for a smaller gain. What
a rival's plot makes is reckoned with the rival's edge. An Orange uses the time
the shared mind gives, but not the number.

Bots walk, take time and use rooms like people. The difficulty is chosen in the
settings: Lenient, Standard or Ruthless. It changes how often a bot looks at an
auction, how far its idea of a price strays, how quickly it sets off in a land
rush, how many rounds of work it pays for in a plot, how much it buys ahead and
how far from the best offer it haggles. Bots never get hidden information or
extra money.

In a Cull a bot runs down the nearest human and pounces when one is in reach. It
looks again as often as it looks at an auction, so the difficulty decides how
often it runs to where someone was. An average bot catches about 60% of the
humans it chases.

---

## 12. Testing

| Layer       | How                                                                                                                                                                                   |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rules       | Unit tests per phase. `proptest`: nothing goes negative, goods only appear or vanish at listed sources and sinks, random input never panics                                           |
| Determinism | Play a fixed game on each world, a quick one and a campaign, in which a seat changes hands and every colony event happens, and compare hashes, **natively and in wasm**               |
| Secrecy     | Test that no `View` or message contains Unrest, but for the mind's, the humans' score, unsurveyed Nepeta, a plotter out of earshot, a rival's personal event or what is still to come |
| Screens     | Headless plurimus app with `insta` snapshots, using the `test-util` feature                                                                                                           |
| A release   | The packages are installed on systems they are for, where the game has to start, draw and end. On Windows it has to start and go on                                                   |
| A server    | `Room` with lines that need no network. `sapiend` from outside, through the machine's own `ssh`, with everything it refuses                                                           |
| Balance     | The `balance` binary, run on demand                                                                                                                                                   |

Headless rendering:

```rust
let mut app = App::new();
app.add_plugins(TerminalPlugins);                 // no backend
app.insert_resource(TerminalSize::new(144, 42));
app.add_plugins(GamePlugin { /* … */ });
app.update();
press_key(&mut app, Key::ArrowRight);             // plurimus::testing
let frame = composed_styled_frame(&app);
```

**Balance targets** are for 2,000 bot games on each world. `balance` plays them
through `Host`, prints each measure beside its target, then what became of each
good, and fails when a target is missed on any of the worlds. `--world <name>`
plays one world alone, and `--mode <name>` one mode.

These are Standard's targets. The Penal colony is meant to be restless: there
0-5% of games have no Cull, 15-35% have one and 60-85% two or more. The races'
rates count the 2,000 games between tempers and difficulties too, because 2,000
leave an error of about 1.5 points either way.

| Measure                               | Target               |
| ------------------------------------- | -------------------- |
| Units traded between players          | at least 25%         |
| Last place ÷ first place              | 0.65–0.85            |
| Win rate per race                     | 20–30%, Stray 10–20% |
| Win rate per bot's temper             | 15–35%               |
| One Lenient bot among Standard ones   | under 20%            |
| One Ruthless bot among Standard ones  | over 30%             |
| Two that overwork vs two that don't   | 40–60%               |
| Two that serve soup vs two that don't | 40–60%               |
| Games with no Cull                    | 5–20%                |
| Games with one                        | 40–65%               |
| Games with two or more                | 25–50%               |
| Games the humans win                  | 5–10%                |

The other modes have targets of their own, over 4,000 games: Quick on each
world, and campaigns that begin on each in turn. Where a campaign's cell is
empty, Standard's target holds:

| Measure                                  | Quick                            | Campaign              |
| ---------------------------------------- | -------------------------------- | --------------------- |
| Units traded between players             | at least 25%                     |                       |
| Last place ÷ first place                 | 0.70–0.90                        | 0.70–0.90 of the sums |
| Win rate per race                        | 20–32%, Stray 10–22%             | 20–32%, Stray 10–20%  |
| Win rate per bot's temper                | 15–35%                           |                       |
| Games with no Cull                       | 35–60%, Penal colony at most 20% | Standard's, by world  |
| Games the humans win                     | 3–10%                            |                       |
| Campaigns won by who led after one world |                                  | 40–60%                |

---

## 13. Names and art

All art, names, music and text are our own. Nothing in the game is copied or
traced from another one: no sprite, tune, name or line of text. The same goes
for whatever somebody contributes, and for anything a machine made for them.

- Draw a sprite from the descriptions in section 8.6, and never over a picture
  of something else.
- Don't name another game's places, goods or characters in this one, in its code
  or in its files.
- A name on screen has to hold for a cat who finds nothing here funny.
