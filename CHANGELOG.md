# Changelog

## Unreleased

- Flowcharts: interpret `\n` line breaks in labels, center multiline node
  labels, give cylinders room below their top cap, keep subgraph members
  contiguous during rank ordering (routing internal long edges inside the
  subgraph and external ones outside), avoid overlapping edge labels, paint
  edge labels above all edges, shorten the start of `<-->` arrows, and enforce
  the 12 px margin on all sides.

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
