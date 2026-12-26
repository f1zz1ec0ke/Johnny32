# How the port is checked

The technical notes on testing: what is compared with the 1992 program, how,
and where the port differs from it on purpose. The [Readme](../Readme.md) has
the short version.

## What is checked

`bash tools/check.sh` runs everything below, cheapest first. It needs the
original data in `original/`. The default tier takes about half an hour;
`JC_DEEP=1` runs the exhaustive case lists and takes about three hours.
`bash tools/deep.sh` runs that deep tier one piece at a time into `deep/`, skipping the pieces already done, so a
machine that cannot stay up for three hours can get through it in sittings;
its last step merges the saved reach results and holds them to the floor.
Delete `deep/` after changing the code, or it will skip pieces that passed
before the change.

**Unit tests** (`cargo test`) cover the arithmetic, the decoders and the
rules that were easy to read wrongly, and need no data.

**`tools/verify.py`** walks the archive and checks every record decodes,
every script disassembles end to end, the generated tables match the binary,
and a dozen facts about the data the port leans on.

**`tools/difftest.sh`** compares the Rust decoder with the Python one over
every chunk, frame and palette.

**`tools/sweep.py`** plays all 65 scenes the scheduler can pick with the
repaint check on; **`tools/coverage.py`** runs every story day, every holiday
and both halves of the clock; **`tools/framecheck.py`** looks at what the
scenes draw and complains about a blank frame or one that never moves.

The repaint check (`JC_CHECK=1`) holds the port's one structural departure
from the engine to an invariant. The engine re-runs every held frame every
tick; the port paints the backdrop afresh and puts back what each held frame
drew. That is the same picture only if putting a frame back draws exactly what
stepping it drew and changes nothing else, so the check paints every tick a
second time from the retained frames and compares the pixels, the loaded
artwork, the palette, the clip, the sound queue, the generator and each
instance's cursor.

**`jcisle`** scores the composed island against `ISLETEMP.SCR`, which is the
1992 engine's own render of it: the island at 96.5%, the palm trunk at 95.2%,
the fronds at 90.5%, and the whole composition at 92.3% over 18,248 painted
pixels. A piece one pixel out drops into single figures, so it is a sharp
check. This is the only place in the data where the original's pixels exist
to be compared.

**`tools/oracle.py`** is the main check. It runs the original's own functions
inside `tools/x86.py` and diffs the answers against `jcoracle`:

```
  rand        256 answers, all identical
  weighted    256 answers, all identical
  phase      2304 answers, all identical
  choose      256 answers, all identical
  choose2     256 answers, all identical
  choose4     256 answers, all identical
  queue        16 answers, all identical
  queue6       16 answers, all identical
  place      1536 answers, all identical
  adslen     2688 answers, all identical
  holiday     366 answers, all identical
  backdrop     64 answers, all identical
  repeat       12 answers, all identical
  island     8320 answers, all identical
  route      4736 answers, all identical
  turn        512 answers, all identical
  blocks     2688 answers, all identical
  seqpass    1662 answers, all identical
  seqrun     1056 answers, all identical
  codec       181 answers, all identical
  ttm        51475 answers, all identical
  tick       1072 answers, all identical
  water      1809 answers, all identical
  run        1500 answers, all identical
```

In order: the generator; the weighted chooser; the time-of-day arithmetic,
exhaustively; the scene chooser at three categories; the queue builder at two
times of day; where the island is dropped; the ADS instruction-length
function along every shipped script; the holiday calendar over a whole year;
the backdrop and island-placement bitmasks, exhaustively; how a scene's repeat
operand is stored; which way Johnny walks and which way he turns; where every
ADS block ends; one pass and then many passes of every ADS sequence inside the
engine's own interpreter; the original's LZW and RLE over every compressed
leaf; every frame of every TTM script through the original's frame runner;
whole passes of the engine, a scene at a time; the water and the sky --
every wave, glint and cloud in the engine's own arrays, pass by pass, for
nine kinds of backdrop; and the outer loop itself, `seg4:0x06BF`, driven
fifteen hundred passes with the scenes stood in for on both sides -- the
queue builder, the walk driver, the idles, the landings, the story and the
generator's whole state after every pass. `tools/listing.py` checks the
listing above against what the oracle printed, so it cannot go stale.

**`tools/reach.py`** measures how much of the scripts those queries actually
run, because agreement over an unreached instruction means nothing. Of the
2,688 words in the ten ADS scripts, 446 are structure the dispatcher is never
handed: headers, terminators, joiners, random-block separators, opcodes with
no handler, and the word after an `F010` that stops its own sequence. Each is
set aside with its reason read out of the binary, and a run that dispatches an
excused word fails. At the deep tier the queries reach all 2,242 of the rest,
all 6,631 TTM frames and all 611 scene markers, and every one of those cases
is a case the oracle diffs.

What the oracle found while it was being built is worth knowing, because each
one is a mistake a port made from the data alone would make: the `1420` and
`1430` joiners are AND and OR, not two spellings of one link; `1510` and
`1520` are different instructions; a `1350` guard means "has just ended", not
"is running"; the block skipper treats `1520` and the `10x0` guards as
ordinary words; bitmap slots belong to the loaded file, not the screen; the
clip and drawing colours belong to the instance; the draw order is the order
of the `1111` markers in the files, not play order; the script runs before the
instances each tick; a delay of zero is not a delay of one; and `A404` draws a
circle from its height alone.

## Where the port departs from the binary

Everything the port does is meant to be what the binary does, with these
exceptions. All of them are switched by `JC_FAITHFUL=1`, which restores the
original's behaviour.

* **The walk router.** One route block's weights sum to 150 while the
  original draws `rand() % 100`, so its last two options can never fire; they
  are the only ones that walk Johnny straight from area 1 to area 5. The port
  draws against the sum, as the engine's other two weighted pickers do.
* **The shells.** `seg3:0x02EA` draws a starfish and two shells on the beach.
  `ISLETEMP.SCR`, the engine's own render of the island, does not have them
  anywhere, and the composition matches it better without them.
* **The clouds.** The engine has a cloud walk that moves the clouds and
  refills the sky, but its per-pass backdrop function is called in a way that
  skips it, so in the original the clouds never move. The port runs the walk
  every pass, which is what the code was written to do.

## What cannot be checked

Two things are not verified against the binary because they cannot be. The
sprite blit is GDI's, so there is no inner loop of Sierra's to compare; the
port writes its own. And the three ocean screens use palette index 0, the
transparency key, across large patches of open water; what the engine shows
there is not known, and the port shows the water they sit in.

## The two clocks

`Speed` is a percentage of the original's pace. The engine has two clocks: a
16 ms software tick that counts every delay down, and a 55 ms Windows timer
that runs one pass of everything -- the surf, the walk, one step of the
running scene. A frame that asks for a delay of one tick is still on screen
for a whole pass, and the port keeps both clocks (`tools/oracle.py run` and
`tick` hold it to them). The machines of the day could not keep even that
pace, which is why the screensaver is remembered as slower still.
