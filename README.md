# commodore-paula-8364

Commodore's Paula (8364): the Amiga's audio, disk and interrupt controller,
as a Rust crate you can use on its own.

| Crate | Registry |
|---|---|
| [`emu198x-commodore-paula-8364`](https://github.com/emu198x/commodore-paula-8364/tree/main/crates/emu198x-commodore-paula-8364) | [crates.io](https://crates.io/crates/emu198x-commodore-paula-8364) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Amiga machines use it, and so does
[Play198x](https://play198x.github.io/) for tracker music.

## What it models

Paula holds several register groups on one die. They are separable: a
program that only wants audio need not drive the disk side.

- **Interrupts:** INTENA and INTREQ, 14 sources mapped to 6 priority levels.
- **Audio:** four DMA-driven channels, manual (non-DMA) playback, and ADKCON
  volume and period modulation.
- **Disk:** disk DMA and the MFM front end, including sync detection.
- **Serial:** a UART clocked bit by bit from `SERPER`, with TXD and RXD pins.
- **Controller ports:** POTGO, POTGOR and the POT data registers.

The crate knows nothing about the rest of the machine. The caller supplies
the clock, grants DMA slots and reads chip memory.

It models a single 8364 and makes no distinction between chip revisions. I
have not checked whether any revision behaves differently.

## Using it

```rust
use emu198x_commodore_paula_8364::Paula8364;

let mut paula = Paula8364::new();
```

The [API documentation](https://docs.rs/emu198x-commodore-paula-8364) is on
docs.rs.

## How it is checked

Each row is a group of tests in
[`tests/`](https://github.com/emu198x/commodore-paula-8364/tree/main/crates/emu198x-commodore-paula-8364/tests). "Reference
emulators" means behaviour compared with WinUAE or vAmiga, which are
implementations, not measurements of hardware.

| Area | Checked against |
|---|---|
| Interrupt enable and request registers | *Amiga Hardware Reference Manual* |
| Audio channel state machine | *Amiga Hardware Reference Manual*, chapter 5 and figure 5-8 |
| Audio start-up length, cancelled start-up, DMA handover | Reference emulators |
| Audio period reload and modulation | vAmiga |
| Audio interrupts, manual playback, live sample attachment | Reference emulators |
| Disk DMA and MFM sync | *Amiga Hardware Reference Manual*, chapters 2 and 8 |
| Serial port and ADKCON | *Amiga Hardware Reference Manual* |
| Controller ports | *Amiga Hardware Reference Manual*; button bits against WinUAE and vAmiga |

No test here compares the crate with a recording from a real Amiga. The
[audio conformance corpus](https://github.com/emu198x/commodore-paula-8364/tree/main/test-data/commodore/amiga/paula-audio) is built
so that such recordings can be added.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Acommodore-paula-8364),
where Paula's issues carry the `chip:commodore-paula-8364` label. This list
was last checked against it on 10 December 2026.

- **POTGOR reads the wrong value.** With POTGO never written, an A500 reads
  `$0500`; this crate reads `$5F00`. It echoes the output bits and reports
  undriven pins as high. Photographs of real hardware confirm the expected
  values.
  ([emu198x#2479](https://github.com/emu198x/emu198x/issues/2479))
- **The POT counters do not count.** Paddles and other analogue controllers
  read nothing useful.
  ([emu198x#101](https://github.com/emu198x/emu198x/issues/101))

## Uncertainties

These are places where I don't know that the crate is right.

- **Which stereo side each channel goes to.** The crate sends channels 1 and
  2 left and 0 and 3 right, following the audio chapter of the *Hardware
  Reference Manual*. The same manual's connector table, and Abacus's *Amiga
  System Programmer's Guide*, say the reverse. A recording from a real A500
  would settle it.
  ([emu198x#1514](https://github.com/emu198x/emu198x/issues/1514))
- **Interrupt timing.** An Amiga built on this crate takes interrupts
  earlier than a real A500. How much of that delay belongs to Paula and how
  much to the 68000 is not yet known.
  ([emu198x#2476](https://github.com/emu198x/emu198x/issues/2476))
- **Timing inside a whole machine.** The audio tests grant DMA slots by
  hand. They show Paula's own counters are right; they do not show its
  phase against the rest of the Amiga.
- **When a block's start address is taken.** The crate loads AUDxLC for the
  next block as the current block's last word arrives. The *Hardware
  Reference Manual* times the length counter there (figure 5-8), but leaves
  open exactly when Agnus reloads its pointer. Writing AUDxLC after the audio
  interrupt is safe either way. A probe on a real Amiga, moving the write one
  clock at a time, would settle it.
- **Analogue output.** Sample amplitudes are the manual's nominal values.
  The crate has no measured model of the output stage, its noise or its
  distortion.

## Not modelled

- **The disk overrun bit in DSKBYTR.** A byte left unread is replaced by the
  next one, and no overrun is reported.

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use this crate on its own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which chip is at fault before filing.

The most useful reports name the Amiga model and revision, include the
program or register sequence, and say what real hardware does and how you
know: a manual page, a recording, or a test from a suite such as vAmigaTS.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

The crate is versioned on its own and bumps only when it changes; see the
[changelog](https://github.com/emu198x/commodore-paula-8364/blob/main/crates/emu198x-commodore-paula-8364/CHANGELOG.md). Releases go
through release-plz: merging its release pull request tags the crate and
publishes it.

Licensed GPL-2.0-or-later.
