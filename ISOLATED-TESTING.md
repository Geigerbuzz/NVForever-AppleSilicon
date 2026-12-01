# Isolated testing — do not touch the owner's session

The owner's keyboard, pointer, Space and display scaling are **not test equipment**.
Every automated run must follow these rules.

## Hard rules

1. **Never use `--window fullscreen` or `--window borderless` in a test.** They can change
   the display mode/scaling and switch Spaces. A test renders in a **windowed** surface of
   the requested size. Use `./background-run.sh` (defaults to 3024x1964).
2. **Never take focus.** Set `NVF_TEST_RUN_UNFOCUSED=1` and pass `--window-unfocused`.
   The window must not become key; the cursor grab path is disabled because it requires
   `window.focused`.
3. **Never call the `focus` helper or AppleScript-activate the game** in a measurement.
   `bench.sh` used to do this; it no longer does.
4. **Launch from the dedicated measurement Space.** macOS gives no public API to move a
   window to another Space. `--window-unfocused` keeps it on the Space where it was
   created and stops macOS switching to it when you return to your own Space.
5. **Verify isolation** with `NVF_INPUT_DEBUG=1`: the log must say `focused=false` and
   `grab=None` for the whole run. `--window-unfocused` is a creation hint, not a lock:
   macOS can make the window key if it is clicked or activated. Any `focused=true` line
   invalidates the run — abort it, discard the data, and relaunch from the dedicated
   Space. Never launch a measurement from the owner's active Space.
   For automated measurements set `NVF_FOCUS_GUARD=1 NVF_RUN_LOG=/tmp/run.log`;
   `background-run.sh` then kills the game and exits **86** on the first focus gain.
6. **The native size is 3024x1964.** `background-run.sh` defaults to it. A screenshot must
   report `sips -g pixelWidth -g pixelHeight` = 3024 x 1964; a 1898-high drawable is the
   windowed visible frame, not native, and is rejected.
7. **Owner play scripts are not harnesses.** `test-120.sh` and `capture-my-view.sh` are
   interactive: they focus and grab on purpose. Never run them for a measurement.

## Commands

```sh
# one measurement, isolated
./background-run.sh --play --world TheStripWorldNew --cell StripTops \
  --hour 21 --pos=-160,3600,1150 --heading 0 --pitch 0 --fps --run-seconds 10

# screenshot at native, isolated
NVF_SHOT_SIZE=3024x1964 ./shot.sh /tmp/view.png --cell StripTops --hour 21
```

`bench.sh` and `shot.sh` are patched to export `NVF_TEST_RUN_UNFOCUSED=1`; `bench.sh`
also passes `--window-unfocused` and no longer focuses the window. The profiler's own
`run.py` is being updated to use `background-run.sh` semantics.
