# Optional Spotify Radio adapter

The `tests` branch contains a narrowly scoped VISE 1.1 host for the external
Spotify Radio adapter. When the adapter is present, Vidi Vice loads
`mods/worldsmith/spotify-radio/SpotifyRadioVise.asi` and exposes only the
callbacks and native names listed in `core/src/spotify_radio.rs`. This is not a
general ASI loader.

## Status

- The adapter and its Spotify helper executables are not part of the Vidi Vice
  release package.
- `tools/prepare-spotify-radio.ps1` can verify a separately obtained setup
  against its SHA-256 sidecar and stage the required files under this project's
  `target/` directory. It does not install files into the game or patch game
  archives.
- Keep the adapter's `CREDITS.md`, `LICENSE`, and `VISE-LICENSE.txt` with any
  staged copy. See [NOTICE.md](../NOTICE.md).
- Source compilation and focused host string-validation tests do not prove ABI
  compatibility or playback. Runtime testing in the game is still pending.

Do not describe this integration as a verified feature until the adapter loads,
shuts down cleanly, and playback behavior has been observed in the supported
runtime.
