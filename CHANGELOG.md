# Changelog

## Unreleased

- `diagram()`: cache laid-out diagrams per egui context across repaint frames.
- Flowcharts: apply `classDef`, `class`, `style`, and `:::class` colours to
  nodes and subgraphs with automatic contrasting text.
- Titles: render YAML frontmatter `title:` across all diagram kinds and
  `title` directives in sequence diagrams.
- Sequence diagrams: support activation bars (`activate`/`deactivate`,
  `->>+`/`-->>-`) and `box ... end` participant groups.
- `split()`: require matching fence characters and accept case-insensitive
  `mermaid` info strings with trailing attributes.
- Add `timeline`, `quadrantChart`, `xychart-beta` (`xychart`), and `kanban`
  diagrams.
- Layout: start cycle-removal DFS from source nodes, tighten ranks by moving
  tight blocks to minimize edge span, track minimum-crossing layer orderings
  with an adjacent-transpose pass, balance cross coordinates via Pool Adjacent
  Violators with aligned dummy chains, spread edge ports evenly across node
  faces, and round polyline bends with quadratic Bézier curves.

## 0.1.4

- Parse: strip leading YAML frontmatter (`--- ... ---`) and keep `%%` inside
  quoted labels.
- Flowcharts: interpret `\n` line breaks in labels, center multiline node
  labels, give cylinders room below their top cap, keep subgraph members
  contiguous during rank ordering (routing internal long edges inside the
  subgraph and external ones outside), size rank gaps per gap, avoid
  overlapping edge labels, paint edge labels above all edges, shorten the
  start of `<-->` arrows, support `--o|...|`, `--x|...|`, `o--o`, `x--x`, and
  `<-- text -->`, and enforce the 12 px margin on all sides.
- Sequence diagrams: avoid panicking on empty frames without lanes, position
  `Note left of`/`right of` beside lanes with left-margin shifting, and size
  canvas width for long self-message labels.
- Git graphs: support quoted branch names and reserve vertical/horizontal
  margin for top-lane tags and commit labels.
- Pie charts: compute width from legend text and title instead of a fixed
  560 px.
- Entity-relationship diagrams: honor `direction` (`LR`, `RL`, `TB`, `BT`).

## 0.1.3

- Flowcharts: space subgraphs across and between ranks so sibling and nested
  subgraph boxes and titles do not overlap.
- Flowcharts: support hyphenated node IDs, lowercase and `;`-terminated
  directions, invisible links (`~~~`), edges targeting subgraph IDs, and
  subgraph-local `direction` overrides.
- Sequence diagrams: omit arrowheads on `->` and `-->` messages.
- `diagram()`: assign each call a distinct `ScrollArea` ID.

## 0.1.2

- Upgrade egui, eframe and egui_kittest to 0.37, egui_commonmark to 0.26,
  and refresh transitive dependencies.

## 0.1.1

- Gantt: `tickInterval` (`1day`, `2week`, `1month`, ... as d3's `every`;
  over 1000 ticks falls back to automatic ones) and the today line
  (`todayMarker off` or CSS `stroke`, `stroke-width`, `opacity`). In a
  browser today is local time, elsewhere UTC.
- Git graphs: cherry-pick commits carry Mermaid's cherry marker.

## 0.1.0

First release: Mermaid layout and painting, for egui 0.36.
