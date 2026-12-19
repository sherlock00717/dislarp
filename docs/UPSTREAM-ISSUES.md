# Upstream issues

Known problems inherited from upstream Yapfast v0.5.0 that Dislarp does not
fix here. Each entry names the test or behaviour, how to see it, and what
the fix would be.

## Failing test: stream audio while sharing

- Test: `tests::calls::stream_audio_can_change_while_sharing_without_picking_a_new_source`
- Crate: `dislarp-iced`
- Seen on: clean upstream v0.5.0 (commit `f899b469`) and on
  `wip/all-features`.
- What fails: after choosing "No audio" in the share popup, the test expects
  the popup to stay open, but the app closes it (assertion: left `None`,
  right `Some(Share)`).
- Effect: `scripts/check --fast` ends with exit code 101 for this test only.
  Every other test passes.
- Next step: decide with upstream whether the popup should stay open or the
  test should expect it to close, then update the test or the popup code and
  add a regression test.
