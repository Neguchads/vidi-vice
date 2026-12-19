# Vidi Vice menu visual refresh

## Intent

Use the user's exact neon coastal panorama as the menu header background, add the Vidi Vice / Mod Menu wordmark in the supplied lettering style, and keep the menu body dark and readable.

## Implementation

- `assets/vidi-vice-background.png` is an unchanged copy of the user's 718×162 image. It keeps the striped sun centered and the sports car visible on the right.
- `assets/vidi-vice-header.png` layers the transparent Vidi Vice wordmark at the left, clear of the sun and car. `tools/banner.py` packages the composite into three opaque mip levels in `core/src/banner.bin`.
- At menu widths 308 and 440 px, the panoramic header is 69 and 99 px high, preserving the image's aspect ratio.
- `Menu > Appearance` includes a saved panel-opacity slider (65–100%, default 85%) and saved font selector. GTA VI Art Deco is the default, followed by Chalet 1960, Arial and Segoe UI. The first two are family names only; no proprietary font file is bundled, so Windows may substitute another installed face if the game font is unavailable to GDI. Rockstar has not publicly confirmed the exact GTA VI in-game UI face; Art Deco is documented as a web font [in this font overview](https://www.realfontfinder.com/blog/what-font-does-gta-6-use).
- `core/src/menu.rs` uses the composite when available and falls back to text if it cannot load. Panel opacity affects the dark menu body while the banner remains unchanged. Locale-specific font fallback remains active for Chinese glyphs.
- Required upstream attribution remains: `worldsmith by worldsmithh`.

## Acceptance scenarios

1. Compare `assets/vidi-vice-background.png` with the supplied panorama: dimensions and pixels should match exactly.
2. Build the banner with `python tools/banner.py`: expected three valid opaque mip levels for the 718×162 panorama.
3. Run `cargo test --release --locked -p worldsmith-core banner_unpacks_and_resizes`: expected successful unpacking and correct 69/99 px heights.
4. Capture the PT-BR menu: expected the requested panorama, separate stylized wordmark at left, centered sun, visible car, dark panel and readable rows. The Appearance page must show the opacity/font controls and their persisted defaults. A live in-game check remains necessary to confirm runtime appearance and font availability.
