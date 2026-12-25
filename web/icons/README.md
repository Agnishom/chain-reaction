# The app's icon

- `icon.svg` is the app's icon: the "Bubbles" drawing below, filled with a warm radial gradient
  (yellow at the centre, through orange, to vermilion at the edge, like a pile about to react),
  scaled to 86% and centred on a dark rounded square (`#161618`, the dark theme's background,
  also the splash colour). Only the colours, the background and the scale were changed; the
  drawing's path is the original's.
- `bubbles-lorc.svg` is the original, unchanged: "Bubbles" by Lorc
  (<https://lorcblog.blogspot.com>), from [game-icons.net](https://game-icons.net/1x1/lorc/bubbles.html),
  licensed under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Fetched on
  2026-12-24 from `game-icons/icons` at commit `c10320edc7` (`lorc/bubbles.svg`, 2,695 bytes,
  SHA-256 `0425af88dc7ce788aebf5b728f3f7409511cd29b2268253521d0dccd77f9ed21`); the drawing was
  first committed there on 2016-05-01.

`icon.svg` is therefore an adaptation of Lorc's work, and is also under CC BY 3.0, as the
repository's [LICENSE](../../LICENSE) says. Wherever the icon is shown with credits (the README,
the start screen's _Credits_, the credits page), credit it as: "Icon adapted from Bubbles by
Lorc, game-icons.net, CC BY 3.0".

- `icon-maskable.svg` is the maskable variant, for launchers that crop icons to a circle or a
  rounded square: the same drawing on a full square without rounded corners, scaled by a further
  0.78 about the centre, so that it lies within 39.7% of the size from the centre, inside the
  safe circle of 40%. Both SVGs carry the credit in a comment.

The PNGs the web app manifest needs are rendered from these two files by the flake's `web-icons`
(resvg, then oxipng) and copied into `web/public/icons` at build time, never committed:
`icon-192.png` and `icon-512.png` from `icon.svg`, `maskable-192.png` and `maskable-512.png` from
`icon-maskable.svg`, and `apple-touch-icon.png` (180 pixels) from `icon.svg` on `#161618`, since
iOS fills transparent corners with black. The manifest also lists `icon.svg` itself.
