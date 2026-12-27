# Compare Lambda pointer gestures with Oculus

This optional Linux host experiment replays 11 scenarios through the Lambda
desktop controller and the Oculus adapter. It runs independently of the
Anomalous boot and build. No desktop sources, SDK or recordings ship here.

## Run a fresh comparison

Use Python 3.10+, a C11 compiler, pkg-config, SDL2 2.26+ and PangoCairo
development files. Supply trusted local sources and a Linux development SDK
with `hive.zip`, `nilstd`, `nilcompiler`, `nilinterpreter`, `nilassembler` and
`nillinker`. The assembler must support `--hvb-check` and `--hvb-roundtrip`.
Run from this directory. Replace the paths below with your locations.

```sh
export NIL_SDK=/path/to/development/sdk
export LAMBDA_SRC=/path/to/exec-lambda/src
export OCULUS_SRC=/path/to/exec-anomalous/oculus/src/oculus
export DISPLAY_ROOT=/path/to/exec-nil-framework-display
python3 -B -m unittest test_replay
./compare.py --experiment
```

The experiment replays fixed-strip coordinates. Use Lambda revision
`fcebdb3` or another version in which `desktop_input` handles strip presses.
Measured UNIBAR builds dispatch those actions separately. Use
`./djinn run -- oculus-desks-smoke` from the Anomalous root to check those
builds. The Oculus tree needs `lambda/core.ny`, the Matrix modules it imports
and `lambda/dock_legacy.ny` when Core imports the dock adapter.
The SDK and host sources are separate development dependencies. The unit
tests only need Python. A live run works without a graphical session.

`--experiment` opts into building an additional nested provider in temporary
storage. [The transform](experiment.py) verifies the two original calculations
by digest before changing either. Unknown provider code stops the experiment.
The source checkouts stay untouched.

The [SDL helper](capture.c) injects actual button and motion events on the
dummy driver and inspects presented rectangle fills. The [Hivemind builder](gestures.py)
embeds both captures and an independent edge calculation into a binary source
module. The assembler checks and round-trips that module. The [Ny driver](replay.ny)
compares the stock provider, Oculus and the trial provider after each event
using separate documents and permission histories. Cancel goes directly to
the controller. VM and native output must agree.

At 1365 × 769, try the dock at local pixel (197, 30). A provider truncating
pointer coordinates reports x = 144 and selects Clock. Oculus selects
Geometry at x = 145. The trial floors paint boundaries and maps a pixel
`p` on an axis of extent `E` to `floor((1000*p + 999)/E)`. This selects
the last logical boundary whose first painted pixel is at or before `p`.

Stock differences are reported. Add `--strict` to fail on stock gesture
differences too. A trial mismatch, missing observation or unexpected reference
outcome fails either mode. These targeted cases cover 1:1 scale and synthetic
fills. They do not qualify fractional scaling, text rasterization, a physical
graphics driver or a desktop login session.

## Save and replay

```sh
snapshot=$(mktemp -d)/gestures
./compare.py --experiment --save "$snapshot"
./compare.py --recorded "$snapshot"
```

Use a new private directory outside the checkout. **Only replay recordings
you trust.** Replay executes native code from the recording. Digests detect
accidental changes and cannot establish who made it. Replay needs the matching
`NIL_SDK/nilinterpreter` and a compatible Linux machine. It checks the saved
observations against fresh VM and native execution and reports stored fill
counts. It does not open SDL or rebuild the provider.

## Try a nested window

Supply a built Lambda Linux directory containing `lambda`, `lambda.native`
and `linux-nested.so`. The default preview uses its stock provider and NIL VM.

```sh
./preview --desktop /path/to/exec-lambda/build/linux
./preview --desktop /path/to/exec-lambda/build/linux --native --dark --experiment
SDL_VIDEODRIVER=dummy ./preview --desktop /path/to/exec-lambda/build/linux --once
```

The experimental preview needs `DISPLAY_ROOT` and the C dependencies above.
Drag a card or its lower-right grip, press Escape to cancel, T to change the
palette and Q to close. This launch requests no saved state or direct device
access.
