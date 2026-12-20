# Vidi Vice v0.1.0-beta.1

**Status:** public preview / pre-release
**Platform:** Windows x64, game build 1.0.2.1, Vodka mod loader
**Scope:** current installed development build; single-player only.

## Highlights

- Reworked the menu header with the authorized Vidi Vice panorama, a separate wordmark, a dark panel, and adjustable panel opacity.
- Added saved menu font selection and defaults to the `GTA VI (Art Deco)` family name.
- Includes the current Kerosene parity work in progress, local themes, vehicle build library, menu organization, and other changes from the tagged source tree.

## Install

1. Close Vodka and the game.
2. Extract the archive and run `Install.cmd` with the Vodka installation folder, or copy `worldsmith.dll` to `mods\` and `worldsmith\worldsmith_core.dll` to `mods\worldsmith\`.
3. Start the game and open the menu with F8 (or RB + D-pad left).

Back up saves before testing. Do not use in multiplayer. To remove the mod, close the game and run `Uninstall.cmd` with the Vodka folder.

## Verification and limits

- Release workspace tests: loader 2 passed; core 284 passed, 2 ignored.
- Release build, formatting, and whitespace checks passed.
- The installed loader/core pair was compared against the build by SHA-256.
- Renderer captures were reviewed, but in-game appearance, the selected font availability, opacity behavior, and native gameplay effects have not been verified live. This is a preview of ongoing development, not a claim that Kerosene or Chiev parity is complete.
- This package uses the two-DLL source-build layout matching the installed test copy. The standard one-DLL packager needs external game-derived catalog lists that are intentionally not included.

## Files and license

The archive contains the loader, core, install/uninstall scripts, this note, `NOTICE.md`, and `LICENSE`. No game files or data catalogs are included. Software is GPL-3.0-or-later with third-party notices in `NOTICE.md`; the header artwork has separate rights as described there.
