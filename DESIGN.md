# Omilia design reference

Source of truth for anything that should look like Omilia (the app, the
website, release images). Taken from the app's code:
`src/styles/theme.css` (colors), `src/App.css` (type, radii, motion) and
`src/assets/omilia-logo.svg` (logo). If the app changes, update this file.

## Colors

| Role              | Light     | Dark      |
| ----------------- | --------- | --------- |
| Text              | `#0f172a` | `#f8fafc` |
| Background        | `#f8fafc` | `#0f172a` |
| Brand blue        | `#2563eb` | `#60a5fa` |
| Logo stroke / ink | `#1e3a8a` | `#f8fafc` |
| Success (moss)    | `#2f7d5b` | `#86c9a4` |
| Warning           | `#d97706` | `#fbbf24` |
| Error             | `#dc2626` | `#f87171` |

- Primary buttons use `#2563eb` with white text in both themes.
- Greys are mixes, not new hexes: secondary text = text at 60%, mid grey
  `#808080`, lines = grey at 20%, hover wash = grey at 10%.
- Status tints: the status color at 12% (light) / 14% (dark) over the
  background.
- Light theme by default; dark follows `prefers-color-scheme`.

## Type

System fonts only. No web-font downloads.

- Display: `ui-rounded, "SF Pro Rounded", system-ui, "Segoe UI Variable Display", "Segoe UI", sans-serif`
- Body/UI: `system-ui, "Segoe UI Variable Text", "Segoe UI", Roboto, "Noto Sans", sans-serif`
- App scale (px): title 26, row 17, body 15, small 13, label 12, tag 11.
- Sentence case everywhere.

## Shape

- Radii: 16 px panels, 12 px cards, 10 px buttons and fields, 6 px chips.
- The recording pill is fully round (24 px radius, 172 × 40 px at rest).

## Motion

- Easing: `cubic-bezier(0.22, 1, 0.36, 1)` ("glide").
- Short: 160 ms (menus), 180–260 ms (fades, rises), 420–460 ms (pill
  resize, pops).
- Motion only shows what changed. Under `prefers-reduced-motion`, show the
  end state with no animation.

## Logo

- A blue ellipse ring: `ellipse cx=64 cy=64 rx=28 ry=36`, stroke 12, in a
  128 × 128 box. Blue `#2563eb` (dark: `#60a5fa`).
- Keep it as a plain outline: no gradient, shadow or fill.
- The wordmark is "Omilia" in the display font, brand blue.

## Recording pill

- Rounded pill with a pulsing blue dot on the left and a Siri-style wave in
  the middle: three layered ribbons (brand blue, `rgb(72 210 236)`,
  `rgb(178 132 246)`) that swell with the voice, plus a thin center line.
- While transcribing, the wave is replaced by a small spinner.

## Voice and tone

- Plain, short, specific. Say what it does, not how great it is.
- No marketing filler, no exclamation marks.
- Facts we can state: free, offline after a one-time model download,
  Windows 10/11 (64-bit), open source (MIT). Never mention Mac/Linux as
  available.
- Never write the upstream project's name anywhere.
