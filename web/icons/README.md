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

`icon.svg` is therefore an adaptation of Lorc's work, and is also under CC BY 3.0. Wherever the
icon is shown with credits (the README, an About page), credit it as: "Icon adapted from Bubbles
by Lorc, game-icons.net, CC BY 3.0".

The PNG sizes a web app manifest needs (192 and 512, `any` and `maskable`, and an
`apple-touch-icon`) are to be generated from `icon.svg` in the flake, not committed
([pwa-shell](../../devlog/items/pwa-shell.md)).
