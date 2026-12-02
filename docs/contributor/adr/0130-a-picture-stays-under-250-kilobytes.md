# ADR 0130: A picture stays under 250 kilobytes

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | `CLAUDE.md` section 6, which stated a limit of 200 kilobytes |
| Code | `CLAUDE.md`, `docs/contributor/pictures.md`, `scripts/record-demo.py` |
| Tests | No test holds this decision. No command measures a picture. |
| Related | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0125](0125-a-grid-panel-can-draw-lines-between-its-cells-a-frame-and-a-box-round-each-cell.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md) |

## Context

`CLAUDE.md` section 6 told a writer to keep each picture under 200 kilobytes.
The picture `docs/media/demo.gif` of the scene `app` is the largest picture, and
the page `README.md` shows it. The scene draws the built-in dashboard, so each
new part of that dashboard makes the picture larger.

Four changes met the limit. ADR 0108 made each pause of the scene 0.5 seconds
long. ADR 0125 made three more pauses shorter, and ADR 0129 made two more
shorter. After those changes, 2 of 5 pictures of the scene still held more than
200,000 bytes. A writer had to record the scene several times and keep the
smallest picture. The short pauses also gave a reader less time to see the
window that a key holds, and the window that follows the clock.

The owner of the project chose a larger limit over a scene with fewer keys and
over a smaller terminal.

## Decision

The project keeps each picture of `docs/media` under 250 kilobytes, which are
250,000 bytes. The five pauses of the scene `app` that ADR 0125 and ADR 0129
made shorter return to their lengths of before: 1.0 seconds before the keys `-`
and `q`, and 1.5 seconds before the left arrow key, the key `f`, and the key
`0`. The pauses of 0.5 seconds of ADR 0108 stay, because each second key then
shares a frame with a refresh.

## Consequences

- A writer records the scene `app` one time, and no longer several times.
- The page `README.md` loads a picture that is about 5 kilobytes larger.
- The limit still holds no margin without end. A change that brings
  `demo.gif` near 250 kilobytes must make the scene shorter, and it must not
  raise the limit again without a new record.
- No command measures a picture against the limit. A writer measures each
  picture after the script writes it.

## Measurements

- With the short pauses, five pictures of the scene `app` held 200,141, 201,188,
  197,548, 197,909, and 198,461 bytes. ADR 0129 holds this measurement.
- With the pauses of this record, three pictures of the scene held 203,189,
  210,569, and 206,452 bytes. `docs/media/demo.gif` is the first of them.
- The second largest picture, `docs/media/rows.gif`, holds 138,277 bytes.

## Designs that the project rejected

- **A scene `app` that sends fewer keys.** The picture then shows less of the
  program: it selects fewer kinds of panel, or it does not show the keys of the
  time range.
- **A smaller terminal for the scene.** Each panel then shows less, and the
  bottom row of panels can leave the screen.
- **The limit of 200 kilobytes, with several pictures of each scene.** The size
  of a picture changes by about 5 kilobytes from one run of the scene to the
  next run, so the result depends on chance.
