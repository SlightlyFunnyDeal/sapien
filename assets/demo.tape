# Run from the repository root with the release binary first on PATH:
# cargo build --release && PATH=$PWD/target/release:$PATH vhs assets/demo.tape
#
# Every game is another one, so look at what came out: something may have happened
# to the trader before the turn, or a bot may have been faster to the plot.

Output assets/demo.gif
Require sapien

Set Shell bash
Set FontFamily "DejaVu Sans Mono"
Set FontSize 13
Set LineHeight 1
Set Width 1200
Set Height 680
Set Padding 8
Set Framerate 12

# A folder of its own, so nothing of whoever records it shows, and no sound.
Hide
Type@1ms "ALSA_CONFIG_PATH=/nonexistent sapien --data $(mktemp -d) 2>/dev/null"
Enter
Sleep 2s
# Past the intro, with the first suit and race there are, and to the land rush.
Escape
Sleep 1s
Enter@1s 3
Space
Wait+Screen@20s /SUMMARY/
Space
Sleep 1s
Space
Wait+Screen@20s /LAND RUSH/
Show

Sleep 700ms
Left
Sleep 400ms
Space
Sleep 1500ms

Hide
Type "f"
Sleep 500ms
Type "f"
Wait+Screen@240s /YOUR TURN/
Sleep 1s
Show

# Along the corridor and down into the Depot. A key is held for as long as it comes
# again, and 0.6 seconds more.
Left@50ms 12
Down
Left@50ms 8
Down
Left@50ms 8
Down@50ms 4
Sleep 500ms
Space
Sleep 1s
# Straight up from there to the outfitter for Rations.
Up@50ms 24
Sleep 200ms
Space
Sleep 1s
# Out by the left end, and onto the plot beside the base.
Down@50ms 6
Sleep 300ms
Left@50ms 3
Sleep 800ms
Space
Sleep 2500ms

Hide
Wait+Screen@240s /lower your price/
Show
Down@50ms 110
