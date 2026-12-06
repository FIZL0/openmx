# F108b: the web page's touch pad buzzes

The browser's on-screen pad now buzzes like opentennis's (web/touch.js there):

- each press of a control asks `navigator.vibrate(15)`;
- the stick asks a shorter 8 ms buzz once when it reaches full tilt, and again only after it has come back under 90%;
- Firefox for Android is skipped, told apart by its user agent (its vibrate returns true and never vibrates, opentennis
  B525); iPhone browsers have no vibrate, so nothing happens there;
- the Vibration setting (P183) and `--no-vibration` turn it off.

## How the setting reaches the page

The game runs in a worker, so it can't call the page directly as opentennis does (`hstTouchBuzz`):

- web_host.rs `touch_buzz(on)`: a new host call, sent only when the value changes;
- web/worker.js posts it as `{ touchBuzz }`; web/index.html hands it to `window.openmxTouchBuzz` (web/touch.js);
- the menus' frame loop (main/front.rs) and the ride's frame (main/ride.rs, next to the wreck rumble's own Vibration
  check) call it. These four files were outside the brief's file list, but the setting can't reach the page without
  them. Each change is a few lines.

## Check

- New test `the_touch_pad_buzzes` (tests/web.rs) with driver tests/web/touch_buzz.mjs: headless chromium with touch
  emulated and `navigator.vibrate` swapped for a counter. It checks: one press buzzes [15]; the stick at full tilt
  buzzes [8]; held out, or back to 95% and out again, nothing; back under 90% and out again, [8]; with
  `openmxTouchBuzz(false)` nothing; with a Firefox for Android user agent nothing. Passes.
- `HOST_CALLS` in tests/web.rs gets `touch_buzz`, so `the_shell_builds_for_the_browser` checks the wasm asks for it
  and the worker supplies it.

What failed first: the driver re-sent a touch start for the thumb already down, and the stick buzzed again on the
"held" step. The driver now puts the thumb down once and only moves it after that.

**Not verified**

- The real buzz on an Android phone: no Android phone on this machine (the test counts calls to `navigator.vibrate`).
- The whole path from the Settings row to the page (the game in a worker → index.html → touch.js): the browser test
  calls `openmxTouchBuzz` itself, because it runs without the disc and the game module. The wasm build checks that the
  host call exists on both sides.

Next: none.
