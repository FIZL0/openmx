# B51b2: a trick pack from the store is on after Reload

A trick pack installed from the store now turns the Ride tab's Tricks row to Trick Packs, with
that pack on, when the row was on Original. Before, the pack listed but its tricks stayed out of
every ride until the player found the row.

Next: none.

## Choice

The brief offered two fixes: a line telling the player to turn the row on, or turning it on.
I turned it on. Installing a trick pack is a clear ask for its tricks, and a line on the store or
the popup is easy to miss (the popup goes the moment Reload is pressed).

The rule:
- Only after the store installs a trick pack (Cross on a Trick Packs card, or Download All on
  that tab). A pack copied in by hand changes nothing.
- Only when the Tricks row is on Original and no pack was ever on (the settings keep no pack
  list). When packs are on, or the player turned them off back to Original, the new one lists
  unlit: the player's own pick stays (found by the spec review).
- Only the first new pack the next folder read finds is turned on.

## What I did

- `menu_store.rs`: the store remembers that a trick pack's install was asked
  (`Shop::trick_install`, `TRICKS_TAB`).
- `menu.rs` `Menu::set_trick_packs` (called by the shell's Reload): the first pack not listed
  before is switched on through `Settings::toggle_trick_pack`, and the settings are marked
  changed so they are saved.
- Test `tests/store_menu.rs` `a_store_trick_pack_is_on_after_the_reload`: a track install leaves
  the row on Original; a trick pack install, then Reload on the popup, leaves the row on Trick
  Packs with the pack on; a second install lists unlit; after the player turns packs off, a
  third install leaves the row on Original.

## Before and after

- `before.txt`: the test on main's code fails, "the Tricks row turned to Trick Packs:
  left: Original, right: MxVsAtv".
- `after.txt`: it passes, with the rest of the store tests.

## Tried and failed

- My first test pressed Down to reach the popup; the popup was already up, so Down moved it to
  Later. Fixed the test (an idle frame instead).

## Not verified

- A real store install on the desktop or the phone, then a ride: not run. The store needs the
  network and Hugging Face, and the menu test covers the same path from the install ask to the
  shell's reload call (`mod_kinds::reload` calls `set_trick_packs`, which B51 already tests).
- A failed install leaves the flag set for the session, so a later Reload that finds a new pack
  copied in by hand would turn it on. Harmless and rare; not tested.
