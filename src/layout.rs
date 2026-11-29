//! Mermaid source parsed and laid out without egui: flowcharts (`graph`,
//! `flowchart`), state, class and entity-relationship diagrams and mind maps
//! (drawn as flowcharts), sequence, pie, Gantt, journey, git, timeline,
//! quadrant, XY chart and kanban diagrams.
//! Other kinds come back as [`Diagram::Unsupported`]. Coordinates are in
//! points before scaling, origin top left.
//!
//! Flowchart layout is layered (Sugiyama): back edges reversed, ranks by
//! longest path, dummy nodes on long edges, barycenter ordering, then
//! positions pulled towards neighbours and pushed apart. Edges run straight
//! through ranks and bend only between them.
#![allow(clippy::type_complexity)]

/// Width and height of a label (lines split at `\n`).
pub type Measure<'a> = &'a dyn Fn(&str) -> (f32, f32);

#[derive(Debug)]
pub enum Diagram {
    Flow(Flow),
    Sequence(Sequence),
    Pie(Pie),
    Gantt(Gantt),
    Journey(Journey),
    Git(Git),
    Timeline(Timeline),
    Quadrant(Quadrant),
    XyChart(XyChart),
    Kanban(Kanban),
    Unsupported(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rect,
    Round,
    Stadium,
    Circle,
    Diamond,
    Hexagon,
    Cylinder,
    Slant,
    /// A state diagram's start or end.
    Dot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Solid,
    Dotted,
    Thick,
    Invisible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    None,
    Arrow,
    Circle,
    Cross,
}

/// Optional RGB colours applied via `classDef`, `class`, `style`, or `:::class`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub fill: Option<[u8; 3]>,
    pub stroke: Option<[u8; 3]>,
    pub color: Option<[u8; 3]>,
}

impl Style {
    fn merge(&mut self, other: Style) {
        if other.fill.is_some() {
            self.fill = other.fill;
        }
        if other.stroke.is_some() {
            self.stroke = other.stroke;
        }
        if other.color.is_some() {
            self.color = other.color;
        }
    }
}

fn parse_style(css: &str) -> Style {
    let mut style = Style::default();
    for decl in css.split([',', ';']) {
        let Some((name, value)) = decl.split_once(':') else { continue };
        let value = value.trim();
        match name.trim() {
            "fill" => style.fill = css_color(value),
            "stroke" => style.stroke = css_color(value),
            "color" => style.color = css_color(value),
            _ => {}
        }
    }
    style
}

#[derive(Debug)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub shape: Shape,
    /// Centre and size.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Label lines above a dividing line (a class's name over its
    /// members); 0 for none.
    pub rule: usize,
    pub style: Style,
}

#[derive(Debug)]
pub struct Edge {
    pub points: Vec<(f32, f32)>,
    pub label: String,
    pub label_at: (f32, f32),
    pub line: Line,
    pub head: Head,
    /// An arrow at the start as well (`<-->`).
    pub both: bool,
}

#[derive(Debug)]
pub struct Group {
    pub title: String,
    pub rect: (f32, f32, f32, f32),
    pub style: Style,
}

#[derive(Debug)]
pub struct Flow {
    pub title: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
    pub size: (f32, f32),
}

#[derive(Debug)]
pub struct Lane {
    pub label: String,
    pub x: f32,
    pub w: f32,
    pub actor: bool,
}

#[derive(Debug)]
pub enum Step {
    Message { from: f32, to: f32, y: f32, text: String, dashed: bool, head: Head },
    /// A message to oneself, a loop to the right of `x`.
    Loop { x: f32, y: f32, text: String, dashed: bool },
    Note { rect: (f32, f32, f32, f32), text: String },
    /// `loop`, `alt` and the like; `sections` are the `else` lines.
    Frame { rect: (f32, f32, f32, f32), kind: String, label: String, sections: Vec<(f32, String)> },
}

#[derive(Debug)]
pub struct Sequence {
    pub title: String,
    /// Top y of the top participant boxes (0 without a title or box headers).
    pub top: f32,
    pub lanes: Vec<Lane>,
    /// Participant `box ... end` groups behind the lifelines.
    pub boxes: Vec<Group>,
    /// Activation bars `(centre_x, y0, y1)` along lifelines.
    pub activations: Vec<(f32, f32, f32)>,
    pub steps: Vec<Step>,
    /// Height of the participant boxes, drawn at the top and at the bottom.
    pub head: f32,
    pub size: (f32, f32),
}

#[derive(Debug)]
pub struct Pie {
    pub title: String,
    pub slices: Vec<(String, f64)>,
}

/// Strip a leading YAML frontmatter (`--- ... ---`) block, returning any
/// top-level `title:` and the remaining source.
fn strip_frontmatter(source: &str) -> (Option<String>, &str) {
    let mut at = 0;
    while at < source.len() {
        let end = source[at..].find('\n').map_or(source.len(), |i| at + i + 1);
        let line = source[at..end].trim();
        if line.is_empty() {
            at = end;
            continue;
        }
        if line != "---" {
            return (None, &source[at..]);
        }
        let mut title = None;
        let mut close = end;
        while close < source.len() {
            let cend = source[close..].find('\n').map_or(source.len(), |i| close + i + 1);
            let raw = &source[close..cend];
            let trimmed = raw.trim();
            if trimmed == "---" {
                return (title, &source[cend..]);
            }
            if !raw.starts_with([' ', '\t'])
                && let Some(rest) = trimmed.strip_prefix("title:")
            {
                let val = rest.trim();
                let val = val
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .or_else(|| val.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                    .unwrap_or(val)
                    .trim();
                if !val.is_empty() {
                    title = Some(val.to_string());
                }
            }
            close = cend;
        }
        return (None, &source[at..]);
    }
    (None, "")
}

/// Strip a `%%` comment outside double quotes.
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        match bytes[i] {
            b'"' => quoted = !quoted,
            b'%' if !quoted && bytes.get(i + 1) == Some(&b'%') => return &line[..i],
            _ => {}
        }
    }
    line
}

/// The diagram `source` (a fenced block's text) describes.
pub fn parse(source: &str, measure: Measure) -> Diagram {
    let (fm_title, source) = strip_frontmatter(source);
    let lines: Vec<&str> = source
        .lines()
        .map(|l| strip_comment(l).trim())
        .filter(|l| !l.is_empty())
        .collect();
    let Some(first) = lines.first() else {
        return Diagram::Unsupported("empty".into());
    };
    let kind = first.split_whitespace().next().unwrap_or("");
    let mut diagram = match kind {
        "graph" | "flowchart" => {
            let direction = first.split_whitespace().nth(1).unwrap_or("TB");
            Diagram::Flow(flow(&lines[1..], direction, false, measure))
        }
        "stateDiagram" | "stateDiagram-v2" => Diagram::Flow(flow(&lines[1..], "TB", true, measure)),
        "sequenceDiagram" => Diagram::Sequence(sequence(&lines[1..], measure)),
        "pie" => Diagram::Pie(pie(&lines)),
        "gantt" => Diagram::Gantt(gantt(&lines[1..], measure, today())),
        "journey" => Diagram::Journey(journey(&lines[1..], measure)),
        "gitGraph" => Diagram::Git(git(&lines[1..], measure)),
        "timeline" => Diagram::Timeline(timeline(&lines[1..], measure)),
        "quadrantChart" => Diagram::Quadrant(quadrant(&lines[1..], measure)),
        "xychart-beta" | "xychart" => Diagram::XyChart(xychart(&lines[1..], measure)),
        "kanban" => Diagram::Kanban(kanban(source, measure)),
        "classDiagram" | "classDiagram-v2" => Diagram::Flow(classes(&lines[1..], measure)),
        "erDiagram" => Diagram::Flow(entities(&lines[1..], measure)),
        "mindmap" => Diagram::Flow(mindmap(source, measure)),
        other => Diagram::Unsupported(other.to_string()),
    };
    if let Some(title) = fm_title {
        apply_title(&mut diagram, title, measure);
    }
    diagram
}

fn apply_title(diagram: &mut Diagram, title: String, measure: Measure) {
    let (tw, th) = measure(&title);
    let dy = th + 12.0;
    match diagram {
        Diagram::Flow(f) if f.title.is_empty() => {
            f.title = title;
            for n in &mut f.nodes {
                n.y += dy;
            }
            for e in &mut f.edges {
                for p in &mut e.points {
                    p.1 += dy;
                }
                e.label_at.1 += dy;
            }
            for g in &mut f.groups {
                g.rect.1 += dy;
                g.rect.3 += dy;
            }
            f.size = (f.size.0.max(tw + 24.0), f.size.1 + dy);
        }
        Diagram::Sequence(s) if s.title.is_empty() => {
            s.title = title;
            s.top += dy;
            for b in &mut s.boxes {
                b.rect.1 += dy;
                b.rect.3 += dy;
            }
            for (_, y0, y1) in &mut s.activations {
                *y0 += dy;
                *y1 += dy;
            }
            for step in &mut s.steps {
                match step {
                    Step::Message { y, .. } | Step::Loop { y, .. } => *y += dy,
                    Step::Note { rect, .. } => {
                        rect.1 += dy;
                        rect.3 += dy;
                    }
                    Step::Frame { rect, sections, .. } => {
                        rect.1 += dy;
                        rect.3 += dy;
                        for (y, _) in sections {
                            *y += dy;
                        }
                    }
                }
            }
            s.size = (s.size.0.max(tw + 24.0), s.size.1 + dy);
        }
        Diagram::Gantt(g) if g.title.is_empty() => {
            g.title = title;
            let shift = (dy - g.top + 8.0).max(0.0);
            g.top += shift;
            g.bottom += shift;
            for bar in &mut g.bars {
                bar.rect.1 += shift;
                bar.rect.3 += shift;
            }
            for (_, t, b) in &mut g.sections {
                *t += shift;
                *b += shift;
            }
            g.size = (g.size.0.max(tw + 24.0), g.size.1 + shift);
        }
        Diagram::Journey(j) if j.title.is_empty() => {
            j.title = title;
            let shift = (dy - 4.0).max(0.0);
            j.scores = (j.scores.0 + shift, j.scores.1 + shift);
            j.size = (j.size.0.max(tw + 24.0), j.size.1 + shift);
        }
        Diagram::Git(g) if g.title.is_empty() => {
            g.title = title;
            for (_, y) in &mut g.lanes {
                *y += dy;
            }
            for c in &mut g.commits {
                c.at.1 += dy;
            }
            for (a, b, _) in &mut g.lines {
                a.1 += dy;
                b.1 += dy;
            }
            g.size = (g.size.0.max(tw + 24.0), g.size.1 + dy);
        }
        Diagram::Pie(p) if p.title.is_empty() => p.title = title,
        Diagram::Timeline(t) if t.title.is_empty() => {
            t.title = title;
            t.axis_y += dy;
            for (_, _, _, y0, y1) in &mut t.sections {
                *y0 += dy;
                *y1 += dy;
            }
            for p in &mut t.periods {
                p.rect.1 += dy;
                p.rect.3 += dy;
                for (_, r) in &mut p.events {
                    r.1 += dy;
                    r.3 += dy;
                }
            }
            t.size = (t.size.0.max(tw + 24.0), t.size.1 + dy);
        }
        Diagram::Quadrant(q) if q.title.is_empty() => {
            q.title = title;
            q.plot.1 += dy;
            q.plot.3 += dy;
            for p in &mut q.points {
                p.at.1 += dy;
            }
            q.size = (q.size.0.max(tw + 24.0), q.size.1 + dy);
        }
        Diagram::XyChart(xy) if xy.title.is_empty() => {
            xy.title = title;
            xy.plot.1 += dy;
            xy.plot.3 += dy;
            for (y, _) in &mut xy.y_ticks {
                *y += dy;
            }
            for (r, _) in &mut xy.bars {
                r.1 += dy;
                r.3 += dy;
            }
            for (pts, _) in &mut xy.lines {
                for p in pts {
                    p.1 += dy;
                }
            }
            xy.size = (xy.size.0.max(tw + 24.0), xy.size.1 + dy);
        }
        Diagram::Kanban(k) if k.title.is_empty() => {
            k.title = title;
            for col in &mut k.columns {
                col.rect.1 += dy;
                col.rect.3 += dy;
                for card in &mut col.cards {
                    card.rect.1 += dy;
                    card.rect.3 += dy;
                }
            }
            k.size = (k.size.0.max(tw + 24.0), k.size.1 + dy);
        }
        _ => {}
    }
}

/// `classDiagram`: a box of each class's name and members, relations as
/// edges. `..` is dotted; `<|`, `|>`, `<` and `>` are arrows and `*` and `o`
/// circles, at the end they are written on.
fn classes(lines: &[&str], measure: Measure) -> Flow {
    let mut graph = Graph::default();
    let mut members: Vec<Vec<String>> = Vec::new();
    let mut direction = "TB".to_string();
    let mut open: Option<usize> = None;
    // Marked at the left end: laid out left over right, as Mermaid draws a
    // parent over its child, and drawn towards the left.
    let mut flipped = Vec::new();
    let add = |graph: &mut Graph, members: &mut Vec<Vec<String>>, id: &str| {
        let at = graph.node(id, None, Some(Shape::Rect));
        members.resize(graph.nodes.len(), Vec::new());
        at
    };
    for &line in lines {
        if let Some(c) = open {
            match line {
                "}" => open = None,
                member => members[c].push(member.to_string()),
            }
            continue;
        }
        if let Some(d) = line.strip_prefix("direction ") {
            direction = d.trim().to_string();
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let (decl, opens) = match rest.trim().strip_suffix('{') {
                Some(decl) => (decl.trim(), true),
                None => (rest.trim(), false),
            };
            let id = decl.split(|c: char| c.is_whitespace() || c == '[').next().unwrap_or(decl);
            let at = add(&mut graph, &mut members, id);
            if let Some((_, shown)) = decl.split_once('[') {
                graph.nodes[at].1 = label(shown.trim_end_matches(']'));
            }
            if opens {
                open = Some(at);
            }
            continue;
        }
        let (relation, text) = match line.split_once(" : ") {
            Some((relation, text)) => (relation, label(text)),
            None => (line, String::new()),
        };
        let tokens: Vec<&str> = relation.split_whitespace().collect();
        if let Some(op) = tokens.iter().position(|t| (t.contains("--") || t.contains("..")) && !t.starts_with('"')) {
            let name = |ts: &[&str]| ts.iter().find(|t| !t.starts_with('"')).map(|t| t.to_string());
            let cards: Vec<&str> = tokens.iter().filter(|t| t.starts_with('"')).map(|t| t.trim_matches('"')).collect();
            let (Some(left), Some(right)) = (name(&tokens[..op]), name(&tokens[op + 1..])) else { continue };
            let (a, b) = (add(&mut graph, &mut members, &left), add(&mut graph, &mut members, &right));
            let symbol = tokens[op];
            let line_kind = if symbol.contains("..") { Line::Dotted } else { Line::Solid };
            let head_of = |end: &str| match end {
                e if e.contains('|') || e.contains('<') || e.contains('>') => Head::Arrow,
                e if e.contains('*') || e.contains('o') => Head::Circle,
                _ => Head::None,
            };
            let body = symbol.find(['-', '.']).unwrap_or(0);
            let tail = symbol.rfind(['-', '.']).map_or(symbol.len(), |at| at + 1);
            let (at_left, at_right) = (head_of(&symbol[..body]), head_of(&symbol[tail..]));
            let text = match cards.as_slice() {
                [] => text,
                cards => format!("{text} {}", cards.join(" : ")).trim().to_string(),
            };
            match (at_left, at_right) {
                (Head::None, head) => graph.edges.push((a, b, text, line_kind, head, false)),
                (head, Head::None) => {
                    flipped.push(graph.edges.len());
                    graph.edges.push((a, b, text, line_kind, head, false));
                }
                (_, head) => graph.edges.push((a, b, text, line_kind, head, true)),
            }
            continue;
        }
        if let Some((id, member)) = line.split_once(':') {
            let at = add(&mut graph, &mut members, id.trim());
            members[at].push(member.trim().to_string());
        }
    }
    let rules = titled(&mut graph, &members);
    let mut flow = layout(graph, &direction, measure);
    for (node, rule) in flow.nodes.iter_mut().zip(rules) {
        node.rule = rule;
    }
    for k in flipped {
        flow.edges[k].points.reverse();
    }
    flow
}

/// Each node's name over its `rows`; the name's line count, 0 for a node
/// without rows.
fn titled(graph: &mut Graph, rows: &[Vec<String>]) -> Vec<usize> {
    graph
        .nodes
        .iter_mut()
        .zip(rows)
        .map(|(node, rows)| {
            if rows.is_empty() {
                return 0;
            }
            let lines = node.1.lines().count().max(1);
            node.1 = format!("{}\n{}", node.1, rows.join("\n"));
            lines
        })
        .collect()
}

/// `erDiagram`: a box of each entity's name and attributes, relations as
/// edges labelled with their text and cardinalities (`||`, `|o`, `}|`, `}o`).
fn entities(lines: &[&str], measure: Measure) -> Flow {
    let mut graph = Graph::default();
    let mut attributes: Vec<Vec<String>> = Vec::new();
    let mut direction = "TB".to_string();
    let mut open: Option<usize> = None;
    let cardinality = |two: &str| match two {
        "||" => "1",
        "|o" | "o|" => "0..1",
        "}|" | "|{" => "1..*",
        "}o" | "o{" => "0..*",
        _ => "",
    };
    for &line in lines {
        if let Some(e) = open {
            match line {
                "}" => open = None,
                attribute => attributes[e].push(attribute.split('"').next().unwrap_or(attribute).trim().to_string()),
            }
            continue;
        }
        if let Some(d) = line.strip_prefix("direction ") {
            direction = d.trim().to_string();
            continue;
        }
        if let Some(name) = line.strip_suffix('{') {
            let at = graph.node(name.trim(), None, Some(Shape::Rect));
            attributes.resize(graph.nodes.len(), Vec::new());
            open = Some(at);
            continue;
        }
        let (relation, text) = match line.split_once(':') {
            Some((relation, text)) => (relation, label(text)),
            None => (line, String::new()),
        };
        let tokens: Vec<&str> = relation.split_whitespace().collect();
        if let [left, symbol, right] = tokens.as_slice()
            && symbol.len() >= 6
            && (symbol.contains("--") || symbol.contains(".."))
        {
            let (a, b) = (graph.node(left, None, Some(Shape::Rect)), graph.node(right, None, Some(Shape::Rect)));
            attributes.resize(graph.nodes.len(), Vec::new());
            let line_kind = if symbol.contains("..") { Line::Dotted } else { Line::Solid };
            let cards = format!("{} : {}", cardinality(&symbol[..2]), cardinality(&symbol[symbol.len() - 2..]));
            let text = if text.is_empty() { cards } else { format!("{text}\n{cards}") };
            graph.edges.push((a, b, text, line_kind, Head::None, false));
        } else if let [name] = tokens.as_slice() {
            graph.node(name, None, Some(Shape::Rect));
            attributes.resize(graph.nodes.len(), Vec::new());
        }
    }
    let rules = titled(&mut graph, &attributes);
    let mut flow = layout(graph, &direction, measure);
    for (node, rule) in flow.nodes.iter_mut().zip(rules) {
        node.rule = rule;
    }
    flow
}

/// `mindmap`: a tree by indentation, left to right. `((x))` is a circle,
/// `(x)` round, `{{x}}` a hexagon, `[x]` and plain text boxes.
fn mindmap(source: &str, measure: Measure) -> Flow {
    let mut graph = Graph::default();
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for raw in source.lines().skip(1) {
        let raw = strip_comment(raw);
        let text = raw.trim();
        if text.is_empty() || text.starts_with("::") {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        let shapes = [("((", "))", Shape::Circle), ("{{", "}}", Shape::Hexagon), ("))", "((", Shape::Round), ("(", ")", Shape::Round), (")", "(", Shape::Round), ("[", "]", Shape::Rect)];
        let (shown, shape) = shapes
            .iter()
            .find_map(|&(open, close, shape)| {
                let at = text.find(open)?;
                let inner = text[at + open.len()..].strip_suffix(close)?;
                Some((label(inner), shape))
            })
            .unwrap_or_else(|| (label(text), Shape::Rect));
        let at = graph.node(&format!("{}", graph.nodes.len()), Some(shown), Some(shape));
        while stack.last().is_some_and(|&(level, _)| level >= indent) {
            stack.pop();
        }
        if let Some(&(_, parent)) = stack.last() {
            graph.edges.push((parent, at, String::new(), Line::Solid, Head::None, false));
        }
        stack.push((indent, at));
    }
    layout(graph, "LR", measure)
}

/// A label as written: quotes, `\n`, `<br>` and `#quot;` undone.
fn label(text: &str) -> String {
    let text = text.trim();
    let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
    let text = text.strip_prefix('`').and_then(|t| t.strip_suffix('`')).unwrap_or(text);
    text.replace("\\n", "\n").replace("<br/>", "\n").replace("<br>", "\n").replace("<br />", "\n").replace("#quot;", "\"")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Endpoint {
    Node(usize),
    Group(usize),
}

#[derive(Default)]
struct Graph {
    nodes: Vec<(String, String, Shape)>,
    /// Fixed (width, height) overrides for collapsed subgraphs, parallel to `nodes`.
    fixed: Vec<Option<(f32, f32)>>,
    /// Per-node style overrides, parallel to `nodes`.
    node_styles: Vec<Style>,
    /// From, to, label, line, head, both.
    edges: Vec<(usize, usize, String, Line, Head, bool)>,
    /// Edges with at least one subgraph endpoint.
    group_edges: Vec<(Endpoint, Endpoint, String, Line, Head, bool)>,
    /// Title, member nodes, enclosing group index.
    groups: Vec<(String, Vec<usize>, Option<usize>)>,
    /// Optional local direction per group, parallel to `groups`.
    group_dirs: Vec<Option<String>>,
    /// Per-group style overrides, parallel to `groups`.
    group_styles: Vec<Style>,
}

impl Graph {
    fn node(&mut self, id: &str, text: Option<String>, shape: Option<Shape>) -> usize {
        let at = match self.nodes.iter().position(|(n, _, _)| n == id) {
            Some(at) => at,
            None => {
                self.nodes.push((id.to_string(), id.to_string(), Shape::Rect));
                self.nodes.len() - 1
            }
        };
        if let Some(text) = text {
            self.nodes[at].1 = text;
        }
        if let Some(shape) = shape {
            self.nodes[at].2 = shape;
        }
        at
    }
}

/// Openers and closers of node shapes, longest first.
const SHAPES: [(&str, &str, Shape); 12] = [
    ("([", "])", Shape::Stadium),
    ("[[", "]]", Shape::Rect),
    ("[(", ")]", Shape::Cylinder),
    ("((", "))", Shape::Circle),
    ("{{", "}}", Shape::Hexagon),
    ("[/", "/]", Shape::Slant),
    ("[\\", "\\]", Shape::Slant),
    ("[/", "\\]", Shape::Slant),
    ("[", "]", Shape::Rect),
    ("(", ")", Shape::Round),
    ("{", "}", Shape::Diamond),
    (">", "]", Shape::Slant),
];

/// One node at the start of `text`: its id, label, shape and `:::class` if
/// given, and what follows.
fn node_at(text: &str) -> Option<(String, Option<String>, Option<Shape>, Option<String>, &str)> {
    let text = text.trim_start();
    // `[*]` is a state diagram's start or end.
    if let Some(rest) = text.strip_prefix("[*]") {
        return Some(("[*]".into(), None, None, None, rest));
    }
    // Letters, digits, `_`, and internal `-` (so `--`, `->`, `-.` stay edges).
    let mut end = 0;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() || c == '_' {
            end = i + c.len_utf8();
        } else if c == '-' && end > 0 && text[i + 1..].chars().next().is_some_and(|n| n.is_alphanumeric() || n == '_') {
            end = i + 1;
        } else {
            break;
        }
    }
    let (id, mut rest) = text.split_at(end);
    if id.is_empty() {
        return None;
    }
    let mut found = (None, None);
    for (open, close, shape) in SHAPES {
        if let Some(inner) = rest.strip_prefix(open) {
            // A quoted label may hold the closer.
            let stop = if inner.trim_start().starts_with('"') {
                let quote = inner.find('"').unwrap();
                inner[quote + 1..].find('"').map(|q| quote + 1 + q + 1).and_then(|after| inner[after..].find(close).map(|c| after + c))
            } else {
                inner.find(close)
            };
            if let Some(stop) = stop {
                found = (Some(label(&inner[..stop])), Some(shape));
                rest = &inner[stop + close.len()..];
                break;
            }
        }
    }
    // `:::class` after a node styles it.
    let mut class = None;
    if let Some(after) = rest.strip_prefix(":::") {
        let len = after.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-')).unwrap_or(after.len());
        if len > 0 {
            class = Some(after[..len].to_string());
        }
        rest = &after[len..];
    }
    Some((id.to_string(), found.0, found.1, class, rest))
}

/// An edge operator at the start of `text`: its label, line, head, whether
/// it points both ways, and what follows.
fn edge_at(text: &str) -> Option<(String, Line, Head, bool, &str)> {
    let text = text.trim_start();
    let tildes = text.bytes().take_while(|&b| b == b'~').count();
    if tildes >= 3 {
        return Some((String::new(), Line::Invisible, Head::None, false, &text[tildes..]));
    }
    let (prefix_both, text) = if ["o--", "o==", "o-.", "x--", "x==", "x-."].iter().any(|p| text.starts_with(p)) {
        (true, &text[1..])
    } else {
        (false, text)
    };
    let run = text.find(|c: char| !matches!(c, '-' | '=' | '.' | '<' | '>')).unwrap_or(text.len());
    let op = &text[..run];
    let mut rest = &text[run..];
    if op.matches(['-', '=']).count() < 2 && !op.contains(".-") {
        return None;
    }
    let line = if op.contains('=') { Line::Thick } else if op.contains('.') { Line::Dotted } else { Line::Solid };
    let both = prefix_both || op.starts_with('<');
    let mut head = if op.ends_with('>') { Head::Arrow } else { Head::None };
    let mut text_label = String::new();
    // `A -- text --> B`: the operator opens, text, then the operator closes.
    if matches!(op, "--" | "<--" | "==" | "<==" | "-." | "<-.") && rest.starts_with(' ') {
        let closers = ["-->", "---", "==>", "===", ".->", ".-", "--o", "--x"];
        let (at, closer) = closers.iter().filter_map(|c| rest.find(c).map(|i| (i, *c))).min_by_key(|(i, c)| (*i, usize::MAX - c.len()))?;
        text_label = label(&rest[..at]);
        let mut after = &rest[at..];
        let tail = after.find(|c: char| !matches!(c, '-' | '=' | '.' | '>')).unwrap_or(after.len());
        head = if after[..tail].ends_with('>') { Head::Arrow } else { Head::None };
        after = &after[tail..];
        rest = after;
        let _ = closer;
    }
    if head == Head::None
        && (rest.starts_with('o') || rest.starts_with('x'))
        && (rest.len() == 1 || rest[1..].starts_with([' ', '\t', '|']))
    {
        head = if rest.starts_with('o') { Head::Circle } else { Head::Cross };
        rest = &rest[1..];
    }
    let rest = rest.trim_start();
    if let Some(inner) = rest.strip_prefix('|')
        && let Some(close) = inner.find('|')
    {
        return Some((label(&inner[..close]), line, head, both, &inner[close + 1..]));
    }
    Some((text_label, line, head, both, rest))
}

/// Statements of a line, split at `;` outside brackets and quotes.
fn statements(line: &str) -> Vec<&str> {
    let (mut out, mut depth, mut quoted, mut from) = (Vec::new(), 0i32, false, 0);
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '[' | '(' | '{' if !quoted => depth += 1,
            ']' | ')' | '}' if !quoted => depth -= 1,
            ';' if !quoted && depth <= 0 => {
                out.push(&line[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&line[from..]);
    out.into_iter().map(str::trim).filter(|s| !s.is_empty()).collect()
}

fn flow(lines: &[&str], direction: &str, states: bool, measure: Measure) -> Flow {
    let mut graph = Graph::default();
    let mut open: Vec<usize> = Vec::new();
    let mut group_ids: Vec<String> = Vec::new();
    let mut explicit: Vec<bool> = Vec::new();
    let mut class_defs: Vec<(String, Style)> = Vec::new();
    let mut id_classes: Vec<(String, String)> = Vec::new();
    let mut id_styles: Vec<(String, Style)> = Vec::new();
    let (mut starts, mut ends) = (0, 0);
    let mut direction = direction.to_string();
    for statement in lines.iter().flat_map(|l| statements(l)) {
        let word = statement.split_whitespace().next().unwrap_or("");
        match word {
            "click" | "linkStyle" | "note" | "--" => continue,
            "classDef" => {
                let rest = statement[word.len()..].trim();
                if let Some((names, css)) = rest.split_once(char::is_whitespace) {
                    let style = parse_style(css.trim());
                    for name in names.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                        class_defs.push((name.to_string(), style));
                    }
                }
                continue;
            }
            "class" => {
                let rest = statement[word.len()..].trim();
                if let Some((ids, class)) = rest.split_once(char::is_whitespace) {
                    let class = class.trim();
                    for id in ids.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                        id_classes.push((id.to_string(), class.to_string()));
                    }
                }
                continue;
            }
            "style" => {
                let rest = statement[word.len()..].trim();
                if let Some((id, css)) = rest.split_once(char::is_whitespace) {
                    id_styles.push((id.trim().to_string(), parse_style(css.trim())));
                }
                continue;
            }
            "direction" => {
                let d = statement.split_whitespace().nth(1).unwrap_or("TB").to_string();
                if let Some(&g) = open.last() {
                    graph.group_dirs[g] = Some(d);
                } else {
                    direction = d;
                }
                continue;
            }
            "end" => {
                open.pop();
                continue;
            }
            "}" if states => {
                open.pop();
                continue;
            }
            _ => {}
        }
        if word == "subgraph" || (states && word == "state" && statement.ends_with('{')) {
            // `subgraph id [Title]`, `subgraph "Title"` or `subgraph Title`.
            let raw = statement[word.len()..].trim().trim_end_matches('{').trim();
            let (id, title) = match (raw.find('['), raw.ends_with(']')) {
                (Some(open), true) => (raw[..open].trim().to_string(), label(&raw[open + 1..raw.len() - 1])),
                _ => {
                    let title = label(raw);
                    (title.clone(), title)
                }
            };
            let parent = open.last().copied();
            graph.groups.push((title, Vec::new(), parent));
            graph.group_dirs.push(None);
            group_ids.push(id);
            open.push(graph.groups.len() - 1);
            continue;
        }
        if states && word == "state" {
            // `state "Long name" as Id`
            if let Some((name, id)) = statement[5..].split_once(" as ") {
                let at = graph.node(id.trim(), Some(label(name)), Some(Shape::Round));
                explicit.resize(graph.nodes.len(), false);
                explicit[at] = true;
                for &g in &open {
                    graph.groups[g].1.push(at);
                }
            }
            continue;
        }
        let (statement, state_label) = match states {
            true => match statement.split_once(" : ").or_else(|| statement.split_once(':')) {
                Some((a, b)) => (a, Some(label(b))),
                None => (statement, None),
            },
            false => (statement, None),
        };
        // A chain: group (edge group)*, a group being nodes joined by `&`.
        let mut rest = statement;
        let mut previous: Vec<usize> = Vec::new();
        let mut pending: Option<(String, Line, Head, bool)> = None;
        loop {
            let mut group = Vec::new();
            while let Some((id, text, shape, class, after)) = node_at(rest) {
                if let Some(c) = class {
                    id_classes.push((id.clone(), c));
                }
                let has_explicit = id == "[*]" || text.is_some() || shape.is_some();
                let at = if id == "[*]" {
                    // A start where it begins an edge, an end where one arrives.
                    let start = pending.is_none();
                    let name = if start { starts += 1; format!("[*]start{starts}") } else { ends += 1; format!("[*]end{ends}") };
                    graph.node(&name, Some(String::new()), Some(Shape::Dot))
                } else {
                    let shape = shape.or((states && graph.nodes.iter().all(|(n, _, _)| *n != id)).then_some(Shape::Round));
                    graph.node(&id, text, shape)
                };
                explicit.resize(graph.nodes.len(), false);
                if has_explicit {
                    explicit[at] = true;
                }
                for &g in &open {
                    if !graph.groups[g].1.contains(&at) {
                        graph.groups[g].1.push(at);
                    }
                }
                group.push(at);
                rest = after.trim_start();
                match rest.strip_prefix('&') {
                    Some(after) => rest = after,
                    None => break,
                }
            }
            if group.is_empty() {
                break;
            }
            if let Some((text, line, head, both)) = pending.take() {
                for &from in &previous {
                    for &to in &group {
                        graph.edges.push((from, to, text.clone(), line, head, both));
                    }
                }
            }
            previous = group;
            match edge_at(rest) {
                Some((text, line, head, both, after)) => {
                    pending = Some((text, line, head, both));
                    rest = after;
                }
                None => break,
            }
        }
        if let (Some(text), Some(edge)) = (state_label, graph.edges.last_mut())
            && edge.2.is_empty()
        {
            edge.2 = text;
        }
    }
    // Redirect edges targeting subgraph IDs away from phantom standalone nodes.
    let node_to_group: Vec<Option<usize>> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(v, (id, _, _))| {
            if explicit[v] {
                return None;
            }
            group_ids.iter().enumerate().find_map(|(g, gid)| (gid == id && !graph.groups[g].1.is_empty() && !graph.groups[g].1.contains(&v)).then_some(g))
        })
        .collect();
    if node_to_group.iter().any(Option::is_some) {
        let mut remap = vec![None; graph.nodes.len()];
        let mut kept = Vec::new();
        for (v, node) in graph.nodes.into_iter().enumerate() {
            if node_to_group[v].is_none() {
                remap[v] = Some(kept.len());
                kept.push(node);
            }
        }
        graph.nodes = kept;
        for (_, members, _) in &mut graph.groups {
            *members = members.iter().filter_map(|&v| remap[v]).collect();
        }
        let mut node_edges = Vec::new();
        for (from, to, text, line, head, both) in graph.edges {
            match (node_to_group[from], node_to_group[to]) {
                (None, None) => node_edges.push((remap[from].unwrap(), remap[to].unwrap(), text, line, head, both)),
                (gf, gt) => {
                    let a = gf.map_or_else(|| Endpoint::Node(remap[from].unwrap()), Endpoint::Group);
                    let b = gt.map_or_else(|| Endpoint::Node(remap[to].unwrap()), Endpoint::Group);
                    graph.group_edges.push((a, b, text, line, head, both));
                }
            }
        }
        graph.edges = node_edges;
    }
    let resolve_style = |id: &str| -> Style {
        let mut style = Style::default();
        for (target, class_name) in &id_classes {
            if target == id {
                for (name, def) in &class_defs {
                    if name == class_name {
                        style.merge(*def);
                    }
                }
            }
        }
        for (target, direct) in &id_styles {
            if target == id {
                style.merge(*direct);
            }
        }
        style
    };
    graph.node_styles = graph.nodes.iter().map(|(id, _, _)| resolve_style(id)).collect();
    graph.group_styles = group_ids.iter().map(|id| resolve_style(id)).collect();
    layout(graph, &direction, measure)
}

fn normalize_direction(direction: &str) -> String {
    direction.trim().trim_end_matches(';').to_ascii_uppercase()
}

fn connect_rects(ra: (f32, f32, f32, f32), rb: (f32, f32, f32, f32), same: bool) -> (Vec<(f32, f32)>, (f32, f32)) {
    let points = if same {
        let (x1, cy, hh) = (ra.2, (ra.1 + ra.3) / 2.0, (ra.3 - ra.1) / 4.0);
        vec![(x1, cy - hh), (x1 + 22.0, cy - hh), (x1 + 22.0, cy + hh), (x1, cy + hh)]
    } else if ra.2 <= rb.0 || rb.2 <= ra.0 {
        let (ylo, yhi) = (ra.1.max(rb.1), ra.3.min(rb.3));
        let (ya, yb) = if ylo <= yhi { ((ylo + yhi) / 2.0, (ylo + yhi) / 2.0) } else { ((ra.1 + ra.3) / 2.0, (rb.1 + rb.3) / 2.0) };
        if ra.2 <= rb.0 { vec![(ra.2, ya), (rb.0, yb)] } else { vec![(ra.0, ya), (rb.2, yb)] }
    } else if ra.3 <= rb.1 || rb.3 <= ra.1 {
        let (xlo, xhi) = (ra.0.max(rb.0), ra.2.min(rb.2));
        let (xa, xb) = if xlo <= xhi { ((xlo + xhi) / 2.0, (xlo + xhi) / 2.0) } else { ((ra.0 + ra.2) / 2.0, (rb.0 + rb.2) / 2.0) };
        if ra.3 <= rb.1 { vec![(xa, ra.3), (xb, rb.1)] } else { vec![(xa, ra.1), (xb, rb.3)] }
    } else {
        let (ca, cb) = (((ra.0 + ra.2) / 2.0, (ra.1 + ra.3) / 2.0), ((rb.0 + rb.2) / 2.0, (rb.1 + rb.3) / 2.0));
        vec![ca, cb]
    };
    let label_at = if points.len() == 4 {
        ((points[1].0 + points[2].0) / 2.0, (points[1].1 + points[2].1) / 2.0)
    } else {
        ((points[0].0 + points[1].0) / 2.0, (points[0].1 + points[1].1) / 2.0)
    };
    (points, label_at)
}

const GROUP_PAD: f32 = 10.0;
const GROUP_GAP: f32 = 16.0;

fn layout(graph: Graph, direction: &str, measure: Measure) -> Flow {
    let direction = normalize_direction(direction);
    // Subgraphs with a local direction differing from their parent are laid out
    // recursively and collapsed to fixed-size proxy nodes for the parent layout.
    let is_ancestor = |anc: usize, mut g: usize| -> bool {
        while let Some(p) = graph.groups[g].2 {
            if p == anc {
                return true;
            }
            g = p;
        }
        false
    };
    let mut selected: Vec<(usize, String)> = Vec::new();
    for g in 0..graph.groups.len() {
        let Some(local) = graph.group_dirs.get(g).and_then(|d| d.as_deref()) else { continue };
        if graph.groups[g].1.is_empty() {
            continue;
        }
        let local = normalize_direction(local);
        if local == direction || selected.iter().any(|&(a, _)| is_ancestor(a, g)) {
            continue;
        }
        let exclusive = graph.groups[g].1.iter().all(|&v| {
            graph
                .groups
                .iter()
                .enumerate()
                .all(|(h, (_, m, _))| h == g || !m.contains(&v) || is_ancestor(g, h) || is_ancestor(h, g))
        });
        if exclusive {
            selected.push((g, local));
        }
    }
    if !selected.is_empty() {
        return layout_with_local_directions(graph, &direction, &selected, measure);
    }
    let n = graph.nodes.len();
    let across = matches!(direction.as_str(), "LR" | "RL");
    let reverse = matches!(direction.as_str(), "BT" | "RL");
    // Sizes, as (along the ranks, across them).
    let sizes: Vec<(f32, f32)> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(v, (_, text, shape))| {
            let (w, h) = if let Some(Some(fixed)) = graph.fixed.get(v) {
                *fixed
            } else {
                let (w, h) = measure(text);
                match shape {
                    Shape::Dot => (16.0, 16.0),
                    Shape::Circle => {
                        let d = w.max(h) + 24.0;
                        (d, d)
                    }
                    Shape::Diamond => (w + h + 28.0, h + w * 0.35 + 20.0),
                    Shape::Hexagon => (w + 40.0, h + 18.0),
                    Shape::Slant => (w + 36.0, h + 16.0),
                    Shape::Cylinder => (w + 24.0, h + 26.0),
                    _ => (w + 24.0, h + 16.0),
                }
            };
            if across { (h, w) } else { (w, h) }
        })
        .collect();
    // Edges without self-loops; back edges found by DFS are turned round.
    // Start DFS from true sources (in_deg == 0) first, then declaration order,
    // so entry nodes stay at the top even when declared after cycle nodes.
    let mut state = vec![0u8; n];
    let mut reversed = vec![false; graph.edges.len()];
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for (k, e) in graph.edges.iter().enumerate() {
        if e.0 != e.1 {
            out[e.0].push(k);
            in_deg[e.1] += 1;
        }
    }
    fn visit(v: usize, out: &[Vec<usize>], edges: &[(usize, usize, String, Line, Head, bool)], state: &mut [u8], reversed: &mut [bool]) {
        state[v] = 1;
        for &k in &out[v] {
            let w = edges[k].1;
            match state[w] {
                0 => visit(w, out, edges, state, reversed),
                1 => reversed[k] = true,
                _ => {}
            }
        }
        state[v] = 2;
    }
    let mut roots: Vec<usize> = (0..n).collect();
    roots.sort_by_key(|&v| (in_deg[v] > 0, v));
    for v in roots {
        if state[v] == 0 {
            visit(v, &out, &graph.edges, &mut state, &mut reversed);
        }
    }
    let directed: Vec<(usize, usize)> = graph
        .edges
        .iter()
        .zip(&reversed)
        .filter(|(e, _)| e.0 != e.1)
        .map(|(e, &r)| if r { (e.1, e.0) } else { (e.0, e.1) })
        .collect();
    // Ranking constraints and alignment links from edges with subgraph endpoints.
    let ep_members = |ep: Endpoint| -> Vec<usize> {
        match ep {
            Endpoint::Node(v) => vec![v],
            Endpoint::Group(g) => graph.groups[g].1.clone(),
        }
    };
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in &directed {
        adj[a].push(b);
    }
    let reachable = |src: &[usize], dst: &[usize], adj: &[Vec<usize>]| -> bool {
        let mut seen = vec![false; n];
        let mut stack: Vec<usize> = src.to_vec();
        while let Some(u) = stack.pop() {
            if dst.contains(&u) {
                return true;
            }
            if seen[u] {
                continue;
            }
            seen[u] = true;
            stack.extend_from_slice(&adj[u]);
        }
        false
    };
    let mut group_rank_edges: Vec<(usize, usize)> = Vec::new();
    let mut group_links: Vec<(usize, usize)> = Vec::new();
    for &(from, to, _, _, _, _) in &graph.group_edges {
        if from == to {
            continue;
        }
        let ms_from = ep_members(from);
        let ms_to = ep_members(to);
        if ms_from.is_empty() || ms_to.is_empty() || ms_from.iter().any(|u| ms_to.contains(u)) {
            continue;
        }
        if reachable(&ms_to, &ms_from, &adj) {
            continue;
        }
        for &u in &ms_from {
            for &v in &ms_to {
                adj[u].push(v);
                group_rank_edges.push((u, v));
            }
        }
        group_links.push((ms_from[0], ms_to[0]));
    }
    // Longest-path ranks, then tighten tight blocks to minimize total edge span.
    let mut rank = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for &(a, b) in directed.iter().chain(&group_rank_edges) {
            if rank[b] < rank[a] + 1 {
                rank[b] = rank[a] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    if n > 1 && !directed.is_empty() {
        let mut bal = vec![0isize; n];
        for &(a, b) in &directed {
            bal[a] += 1;
            bal[b] -= 1;
        }
        let mut fwd: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut bwd: Vec<Vec<usize>> = vec![Vec::new(); n];
        for &(a, b) in directed.iter().chain(&group_rank_edges) {
            fwd[a].push(b);
            bwd[b].push(a);
        }
        for _ in 0..n {
            let mut moved = false;
            // Push tight blocks forward when their net pull reduces edge span.
            for start in 0..n {
                if bal[start] <= 0 {
                    continue;
                }
                let mut in_block = vec![false; n];
                let mut stack = vec![start];
                let mut block = Vec::new();
                while let Some(u) = stack.pop() {
                    if in_block[u] {
                        continue;
                    }
                    in_block[u] = true;
                    block.push(u);
                    for &w in &fwd[u] {
                        if rank[w] == rank[u] + 1 && !in_block[w] {
                            stack.push(w);
                        }
                    }
                }
                let net: isize = block.iter().map(|&u| bal[u]).sum();
                if net <= 0 {
                    continue;
                }
                let mut slack = usize::MAX;
                for &u in &block {
                    for &w in &fwd[u] {
                        if !in_block[w] {
                            slack = slack.min(rank[w] - rank[u] - 1);
                        }
                    }
                }
                if slack > 0 && slack < usize::MAX {
                    for u in block {
                        rank[u] += slack;
                    }
                    moved = true;
                }
            }
            // Pull tight blocks backward when their net pull reduces edge span.
            for start in 0..n {
                if bal[start] >= 0 {
                    continue;
                }
                let mut in_block = vec![false; n];
                let mut stack = vec![start];
                let mut block = Vec::new();
                while let Some(u) = stack.pop() {
                    if in_block[u] {
                        continue;
                    }
                    in_block[u] = true;
                    block.push(u);
                    for &p in &bwd[u] {
                        if rank[u] == rank[p] + 1 && !in_block[p] {
                            stack.push(p);
                        }
                    }
                }
                let net: isize = block.iter().map(|&u| bal[u]).sum();
                if net >= 0 {
                    continue;
                }
                let mut slack = block.iter().map(|&u| rank[u]).min().unwrap_or(0);
                for &u in &block {
                    for &p in &bwd[u] {
                        if !in_block[p] {
                            slack = slack.min(rank[u] - rank[p] - 1);
                        }
                    }
                }
                if slack > 0 {
                    for u in block {
                        rank[u] -= slack;
                    }
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }
    // Chains through dummy nodes for edges longer than one rank.
    let mut all_rank = rank.clone();
    let mut all_size = sizes.clone();
    let mut chains: Vec<Vec<usize>> = Vec::new();
    for &(a, b) in &directed {
        let mut chain = vec![a];
        for r in rank[a] + 1..rank[b] {
            all_rank.push(r);
            all_size.push((8.0, 8.0));
            chain.push(all_rank.len() - 1);
        }
        chain.push(b);
        chains.push(chain);
    }
    let total = all_rank.len();
    let ranks = all_rank.iter().max().map_or(0, |r| r + 1);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); ranks];
    for v in 0..total {
        layers[all_rank[v]].push(v);
    }
    let mut up: Vec<Vec<usize>> = vec![Vec::new(); total];
    let mut down: Vec<Vec<usize>> = vec![Vec::new(); total];
    for chain in &chains {
        for pair in chain.windows(2) {
            down[pair[0]].push(pair[1]);
            up[pair[1]].push(pair[0]);
        }
    }
    for &(a, b) in &group_links {
        down[a].push(b);
        up[b].push(a);
    }
    // Subgraph membership (including dummies of intra-subgraph edges) before ordering.
    let active: Vec<bool> = graph.groups.iter().map(|(_, m, _)| !m.is_empty()).collect();
    let has_groups = active.iter().any(|&a| a);
    let mut node_groups: Vec<Vec<usize>> = vec![Vec::new(); total];
    for (g, (_, members, _)) in graph.groups.iter().enumerate() {
        if active[g] {
            for &v in members {
                node_groups[v].push(g);
            }
        }
    }
    if has_groups {
        for chain in &chains {
            if chain.len() > 2 {
                let (a, b) = (chain[0], *chain.last().unwrap());
                let shared: Vec<usize> = node_groups[a].iter().copied().filter(|g| node_groups[b].contains(g)).collect();
                if !shared.is_empty() {
                    for &d in &chain[1..chain.len() - 1] {
                        node_groups[d] = shared.clone();
                    }
                }
            }
        }
    }
    // Barycenter sweeps + adjacent transpose, keeping the minimum-crossing layout
    // while preserving subgraph contiguity.
    let mut pos = vec![0usize; total];
    let mut order = vec![0f32; total];
    let sync_pos = |layers: &[Vec<usize>], pos: &mut [usize], order: &mut [f32]| {
        for layer in layers {
            for (i, &v) in layer.iter().enumerate() {
                pos[v] = i;
                order[v] = i as f32;
            }
        }
    };
    sync_pos(&layers, &mut pos, &mut order);
    let count_crossings = |layers: &[Vec<usize>], pos: &[usize]| -> usize {
        let mut total_c = 0;
        for r in 0..ranks.saturating_sub(1) {
            let m = layers[r + 1].len();
            if m < 2 || layers[r].len() < 2 {
                continue;
            }
            let mut bit = vec![0usize; m + 1];
            let mut seen = 0usize;
            for &u in &layers[r] {
                let targets: Vec<usize> = down[u].iter().copied().filter(|&w| all_rank[w] == r + 1).map(|w| pos[w]).collect();
                for &t in &targets {
                    let mut idx = t + 1;
                    let mut le = 0;
                    while idx > 0 {
                        le += bit[idx];
                        idx -= idx & idx.wrapping_neg();
                    }
                    total_c += seen - le;
                }
                for &t in &targets {
                    let mut idx = t + 1;
                    while idx <= m {
                        bit[idx] += 1;
                        idx += idx & idx.wrapping_neg();
                    }
                    seen += 1;
                }
            }
        }
        total_c
    };
    let pair_delta = |u: usize, v: usize, r: usize, pos: &[usize]| -> (usize, usize) {
        let mut before = 0usize;
        let mut after = 0usize;
        if r > 0 {
            for &a in up[u].iter().filter(|&&w| all_rank[w] == r - 1) {
                for &b in up[v].iter().filter(|&&w| all_rank[w] == r - 1) {
                    if pos[a] > pos[b] {
                        before += 1;
                    } else if pos[a] < pos[b] {
                        after += 1;
                    }
                }
            }
        }
        if r + 1 < ranks {
            for &a in down[u].iter().filter(|&&w| all_rank[w] == r + 1) {
                for &b in down[v].iter().filter(|&&w| all_rank[w] == r + 1) {
                    if pos[a] > pos[b] {
                        before += 1;
                    } else if pos[a] < pos[b] {
                        after += 1;
                    }
                }
            }
        }
        (before, after)
    };
    let mut best_layers = layers.clone();
    let mut best_crossings = count_crossings(&layers, &pos);
    for sweep in 0..12 {
        if best_crossings == 0 {
            break;
        }
        let range: Vec<usize> = if sweep % 2 == 0 { (1..ranks).collect() } else { (0..ranks.saturating_sub(1)).rev().collect() };
        for r in range {
            let near = if sweep % 2 == 0 { &up } else { &down };
            let mut raw_key: Vec<(usize, f32)> = layers[r]
                .iter()
                .map(|&v| {
                    let linked = &near[v];
                    let key = if linked.is_empty() { order[v] } else { linked.iter().map(|&u| order[u]).sum::<f32>() / linked.len() as f32 };
                    (v, key)
                })
                .collect();
            if !has_groups {
                raw_key.sort_by(|a, b| a.1.total_cmp(&b.1).then(order[a.0].total_cmp(&order[b.0])));
                layers[r] = raw_key.into_iter().map(|(v, _)| v).collect();
            } else {
                let mut g_sum = vec![0.0f32; graph.groups.len()];
                let mut g_cnt = vec![0usize; graph.groups.len()];
                let mut g_ord = vec![f32::INFINITY; graph.groups.len()];
                for &(v, key) in &raw_key {
                    for &g in &node_groups[v] {
                        g_sum[g] += key;
                        g_cnt[g] += 1;
                        g_ord[g] = g_ord[g].min(order[v]);
                    }
                }
                let g_key: Vec<f32> = (0..graph.groups.len()).map(|g| if g_cnt[g] > 0 { g_sum[g] / g_cnt[g] as f32 } else { 0.0 }).collect();
                raw_key.sort_by(|&(va, ka), &(vb, kb)| {
                    let (ga, gb) = (&node_groups[va], &node_groups[vb]);
                    let mut k = 0;
                    while k < ga.len() && k < gb.len() && ga[k] == gb[k] {
                        k += 1;
                    }
                    let ta = match ga.get(k) {
                        Some(&g) => (g_key[g], g_ord[g], 0u8, g),
                        None => (ka, order[va], 1u8, va),
                    };
                    let tb = match gb.get(k) {
                        Some(&g) => (g_key[g], g_ord[g], 0u8, g),
                        None => (kb, order[vb], 1u8, vb),
                    };
                    ta.0.total_cmp(&tb.0).then(ta.1.total_cmp(&tb.1)).then(ta.2.cmp(&tb.2)).then(ta.3.cmp(&tb.3))
                });
                layers[r] = raw_key.into_iter().map(|(v, _)| v).collect();
            }
            for (i, &v) in layers[r].iter().enumerate() {
                pos[v] = i;
                order[v] = i as f32;
            }
        }
        // Adjacent transpose pass within identical group memberships.
        for _ in 0..4 {
            let mut improved = false;
            for (r, layer) in layers.iter_mut().enumerate() {
                for i in 0..layer.len().saturating_sub(1) {
                    let (u, v) = (layer[i], layer[i + 1]);
                    if node_groups[u] != node_groups[v] {
                        continue;
                    }
                    let (before, after) = pair_delta(u, v, r, &pos);
                    if after < before {
                        layer.swap(i, i + 1);
                        pos[v] = i;
                        pos[u] = i + 1;
                        order[v] = i as f32;
                        order[u] = (i + 1) as f32;
                        improved = true;
                    }
                }
            }
            if !improved {
                break;
            }
        }
        let c = count_crossings(&layers, &pos);
        if c < best_crossings {
            best_crossings = c;
            best_layers = layers.clone();
        }
    }
    layers = best_layers;
    // Subgraph padding in (along, cross) coordinates and rank spans.
    let title_size: Vec<(f32, f32)> = graph.groups.iter().map(|(t, _, _)| measure(t)).collect();
    let a_lo_pad: Vec<f32> = title_size.iter().map(|&(_, th)| if !across && !reverse { GROUP_PAD + th } else { GROUP_PAD }).collect();
    let a_hi_pad: Vec<f32> = title_size.iter().map(|&(_, th)| if !across && reverse { GROUP_PAD + th } else { GROUP_PAD }).collect();
    let c_lo_pad: Vec<f32> = title_size.iter().map(|&(_, th)| if across { GROUP_PAD + th } else { GROUP_PAD }).collect();
    let c_hi_pad: Vec<f32> = vec![GROUP_PAD; graph.groups.len()];
    let g_ranks: Vec<(usize, usize)> = graph
        .groups
        .iter()
        .map(|(_, members, _)| {
            let lo = members.iter().map(|&v| rank[v]).min().unwrap_or(0);
            let hi = members.iter().map(|&v| rank[v]).max().unwrap_or(0);
            (lo, hi)
        })
        .collect();
    // Rank positions; per-gap room for edge labels and subgraph borders.
    let mut gap_labels = vec![0.0f32; ranks.saturating_sub(1)];
    for e in &graph.edges {
        if e.0 == e.1 || e.2.is_empty() {
            continue;
        }
        let (ra, rb) = (rank[e.0].min(rank[e.1]), rank[e.0].max(rank[e.1]));
        if ra < rb {
            let mid = ra + (rb - ra - 1) / 2;
            let (w, h) = measure(&e.2);
            gap_labels[mid] = gap_labels[mid].max(if across { w } else { h });
        }
    }
    let ep_ranks = |ep: Endpoint| match ep {
        Endpoint::Node(v) => (rank[v], rank[v]),
        Endpoint::Group(g) => g_ranks[g],
    };
    for (from, to, text, _, _, _) in &graph.group_edges {
        if from == to || text.is_empty() {
            continue;
        }
        let ((fa, fb), (ta, tb)) = (ep_ranks(*from), ep_ranks(*to));
        let mid = if fb < ta {
            Some(fb + (ta - fb - 1) / 2)
        } else if tb < fa {
            Some(tb + (fa - tb - 1) / 2)
        } else {
            None
        };
        if let Some(mid) = mid {
            let (w, h) = measure(text);
            gap_labels[mid] = gap_labels[mid].max(if across { w } else { h });
        }
    }
    let thicks: Vec<f32> = layers.iter().map(|layer| layer.iter().map(|&v| all_size[v].1).fold(0.0, f32::max)).collect();
    let mut along = vec![0f32; total];
    // Start and end of each rank along the flow.
    let mut bands = Vec::with_capacity(ranks);
    let mut at = 0.0;
    for (r, layer) in layers.iter().enumerate() {
        let thick = thicks[r];
        for &v in layer {
            along[v] = at + thick / 2.0;
        }
        bands.push((at, at + thick));
        let label_r = gap_labels.get(r).copied().unwrap_or(0.0);
        let gap = 44.0 + label_r;
        let rank_gap = if has_groups && r + 1 < ranks {
            let mut exit = layer
                .iter()
                .map(|&v| node_groups[v].iter().filter(|&&g| g_ranks[g].1 == r).map(|&g| a_hi_pad[g]).sum::<f32>())
                .fold(0.0, f32::max);
            let mut enter = layers[r + 1]
                .iter()
                .map(|&v| node_groups[v].iter().filter(|&&g| g_ranks[g].0 == r + 1).map(|&g| a_lo_pad[g]).sum::<f32>())
                .fold(0.0, f32::max);
            if across {
                for g in 0..graph.groups.len() {
                    if !active[g] {
                        continue;
                    }
                    if !reverse && g_ranks[g].1 == r {
                        let a_lo = graph.groups[g].1.iter().map(|&v| along[v] - all_size[v].1 / 2.0).fold(f32::INFINITY, f32::min) - GROUP_PAD;
                        let over = (a_lo + title_size[g].0 + 12.0 - bands[r].1).max(0.0);
                        exit = exit.max(over);
                    } else if reverse && g_ranks[g].0 == r + 1 && g_ranks[g].1 == r + 1 {
                        let max_w = graph.groups[g].1.iter().map(|&v| all_size[v].1).fold(0.0, f32::max);
                        let over = (title_size[g].0 + 12.0 - GROUP_PAD - (thicks[r + 1] + max_w) / 2.0).max(0.0);
                        enter = enter.max(over);
                    }
                }
            }
            if exit > 0.0 || enter > 0.0 {
                let with_label = if label_r > 0.0 { exit + enter + label_r + 24.0 } else { 0.0 };
                gap.max(exit + enter + GROUP_GAP).max(with_label)
            } else {
                gap
            }
        } else {
            gap
        };
        at += thick + rank_gap;
    }
    let length = bands.last().map_or(0.0, |b| b.1);
    // Positions across the ranks: pulled towards neighbours, pushed apart.
    let space = 28.0;
    let cross_space = |u: usize, v: usize| -> f32 {
        if !has_groups {
            return space;
        }
        let exit: f32 = node_groups[u].iter().filter(|g| !node_groups[v].contains(g)).map(|&g| c_hi_pad[g]).sum();
        let enter: f32 = node_groups[v].iter().filter(|g| !node_groups[u].contains(g)).map(|&g| c_lo_pad[g]).sum();
        if exit > 0.0 || enter > 0.0 { space.max(exit + enter + GROUP_GAP) } else { space }
    };
    let mut cross = vec![0f32; total];
    for layer in &layers {
        let mut x = 0.0;
        for (i, &v) in layer.iter().enumerate() {
            if i > 0 {
                x += cross_space(layer[i - 1], v);
            }
            cross[v] = x + all_size[v].0 / 2.0;
            x += all_size[v].0;
        }
    }
    // Alternating downward/upward sweeps using Pool Adjacent Violators for
    // exact L2-optimal placement per layer; dummy-to-dummy chains weight higher
    // so multi-rank edges stay straight.
    for sweep in 0..12 {
        let range: Vec<usize> = if sweep % 2 == 0 { (0..ranks).collect() } else { (0..ranks).rev().collect() };
        for r in range {
            let layer = &layers[r];
            if layer.is_empty() {
                continue;
            }
            let mut wanted = Vec::with_capacity(layer.len());
            let mut weights = Vec::with_capacity(layer.len());
            for &v in layer {
                let mut sum_w = 0.0f32;
                let mut sum_x = 0.0f32;
                for &u in up[v].iter().chain(&down[v]) {
                    let lw = match (v >= n, u >= n) {
                        (true, true) => 8.0,
                        (true, false) | (false, true) => 2.0,
                        (false, false) => 1.0,
                    };
                    sum_w += lw;
                    sum_x += lw * cross[u];
                }
                if sum_w > 0.0 {
                    wanted.push(sum_x / sum_w);
                    weights.push(if v >= n { 4.0 } else { sum_w.min(4.0) });
                } else {
                    wanted.push(cross[v]);
                    weights.push(0.25);
                }
            }
            let mut blocks: Vec<(usize, usize, f32, f32)> = Vec::with_capacity(layer.len());
            let mut off = 0.0f32;
            for i in 0..layer.len() {
                if i > 0 {
                    off += (all_size[layer[i - 1]].0 + all_size[layer[i]].0) / 2.0 + cross_space(layer[i - 1], layer[i]);
                }
                let w = weights[i];
                blocks.push((i, i + 1, w * (wanted[i] - off), w));
                while blocks.len() >= 2 {
                    let len = blocks.len();
                    let (a, b) = (blocks[len - 2], blocks[len - 1]);
                    if a.2 / a.3 > b.2 / b.3 {
                        blocks.pop();
                        blocks[len - 2] = (a.0, b.1, a.2 + b.2, a.3 + b.3);
                    } else {
                        break;
                    }
                }
            }
            let mut off = 0.0f32;
            let mut bi = 0;
            for i in 0..layer.len() {
                if i > 0 {
                    off += (all_size[layer[i - 1]].0 + all_size[layer[i]].0) / 2.0 + cross_space(layer[i - 1], layer[i]);
                }
                while i >= blocks[bi].1 {
                    bi += 1;
                }
                cross[layer[i]] = blocks[bi].2 / blocks[bi].3 + off;
            }
        }
    }
    // Align multi-dummy chains onto a single straight line whenever feasible.
    let mut layer_pos = vec![0usize; total];
    for layer in &layers {
        for (i, &v) in layer.iter().enumerate() {
            layer_pos[v] = i;
        }
    }
    for chain in &chains {
        let dummies = &chain[1..chain.len() - 1];
        if dummies.len() < 2 {
            continue;
        }
        let mut lo = f32::NEG_INFINITY;
        let mut hi = f32::INFINITY;
        let mut sum = 0.0f32;
        for &d in dummies {
            let r = all_rank[d];
            let i = layer_pos[d];
            let layer = &layers[r];
            if i > 0 {
                let prev = layer[i - 1];
                lo = lo.max(cross[prev] + (all_size[prev].0 + all_size[d].0) / 2.0 + cross_space(prev, d));
            }
            if i + 1 < layer.len() {
                let next = layer[i + 1];
                hi = hi.min(cross[next] - (all_size[d].0 + all_size[next].0) / 2.0 - cross_space(d, next));
            }
            sum += cross[d];
        }
        if lo <= hi {
            let aligned = (sum / dummies.len() as f32).clamp(lo, hi);
            for &d in dummies {
                cross[d] = aligned;
            }
        }
    }
    // Separate multi-rank sibling groups (and direct nodes) whose cross spans overlap.
    if has_groups {
        let depths: Vec<usize> = (0..graph.groups.len())
            .map(|mut g| {
                let mut d = 0;
                while let Some(p) = graph.groups[g].2 {
                    d += 1;
                    g = p;
                }
                d
            })
            .collect();
        let max_depth = depths.iter().copied().max().unwrap_or(0);
        let group_cross = |cross: &[f32]| -> Vec<(f32, f32)> {
            let mut bounds = vec![(f32::INFINITY, f32::NEG_INFINITY); graph.groups.len()];
            for g in (0..graph.groups.len()).rev() {
                if !active[g] {
                    continue;
                }
                let (mut lo, mut hi) = bounds[g];
                for &v in &graph.groups[g].1 {
                    lo = lo.min(cross[v] - all_size[v].0 / 2.0);
                    hi = hi.max(cross[v] + all_size[v].0 / 2.0);
                }
                lo -= c_lo_pad[g];
                hi += c_hi_pad[g];
                if !across {
                    hi = hi.max(lo + title_size[g].0 + 12.0);
                }
                bounds[g] = (lo, hi);
                if let Some(p) = graph.groups[g].2 {
                    bounds[p] = (bounds[p].0.min(lo), bounds[p].1.max(hi));
                }
            }
            bounds
        };
        let node_parent: Vec<Option<usize>> = (0..n).map(|v| node_groups[v].last().copied()).collect();
        for d in (0..=max_depth).rev() {
            let parents: Vec<Option<usize>> = if d == 0 {
                vec![None]
            } else {
                (0..graph.groups.len()).filter(|&g| active[g] && depths[g] == d - 1).map(Some).collect()
            };
            for parent in parents {
                let mut items: Vec<(Option<usize>, Vec<usize>, (usize, usize))> = graph
                    .groups
                    .iter()
                    .enumerate()
                    .filter(|&(g, _)| active[g] && graph.groups[g].2 == parent)
                    .map(|(g, (_, members, _))| (Some(g), members.clone(), g_ranks[g]))
                    .collect();
                for v in 0..n {
                    if node_parent[v] == parent {
                        items.push((None, vec![v], (rank[v], rank[v])));
                    }
                }
                if items.len() < 2 {
                    continue;
                }
                for _ in 0..items.len() {
                    let bounds = group_cross(&cross);
                    let span = |bounds: &[(f32, f32)], cross: &[f32], item: &(Option<usize>, Vec<usize>, (usize, usize))| -> (f32, f32) {
                        match item.0 {
                            Some(g) => bounds[g],
                            None => (cross[item.1[0]] - all_size[item.1[0]].0 / 2.0, cross[item.1[0]] + all_size[item.1[0]].0 / 2.0),
                        }
                    };
                    let mut order: Vec<usize> = (0..items.len()).collect();
                    order.sort_by(|&a, &b| {
                        let (la, ha) = span(&bounds, &cross, &items[a]);
                        let (lb, hb) = span(&bounds, &cross, &items[b]);
                        ((la + ha) / 2.0).total_cmp(&((lb + hb) / 2.0)).then(a.cmp(&b))
                    });
                    let mut moved = false;
                    for i in 0..order.len() {
                        for j in i + 1..order.len() {
                            let (ia, ib) = (order[i], order[j]);
                            if items[ia].0.is_none() && items[ib].0.is_none() {
                                continue;
                            }
                            let (ra, rb) = (items[ia].2, items[ib].2);
                            if ra.1 < rb.0 || rb.1 < ra.0 {
                                continue;
                            }
                            let bounds = group_cross(&cross);
                            let (_, ha) = span(&bounds, &cross, &items[ia]);
                            let (lb, _) = span(&bounds, &cross, &items[ib]);
                            let delta = ha + GROUP_GAP - lb;
                            if delta > 0.5 {
                                for &v in &items[ib].1 {
                                    cross[v] += delta;
                                }
                                for layer in &layers {
                                    for k in 1..layer.len() {
                                        let min = cross[layer[k - 1]] + (all_size[layer[k - 1]].0 + all_size[layer[k]].0) / 2.0 + cross_space(layer[k - 1], layer[k]);
                                        cross[layer[k]] = cross[layer[k]].max(min);
                                    }
                                }
                                moved = true;
                            }
                        }
                    }
                    if !moved {
                        break;
                    }
                }
            }
        }
    }
    let left = (0..total).map(|v| cross[v] - all_size[v].0 / 2.0).fold(f32::INFINITY, f32::min);
    let left = if left.is_finite() { left } else { 0.0 };
    let width = (0..total).map(|v| cross[v] + all_size[v].0 / 2.0 - left).fold(0.0, f32::max);
    let margin = 12.0;
    // (along, across) to (x, y).
    let place = |a: f32, c: f32| -> (f32, f32) {
        let c = c - left + margin;
        let a = if reverse { length - a } else { a } + margin;
        if across { (a, c) } else { (c, a) }
    };
    let nodes: Vec<Node> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(v, (id, text, shape))| {
            let (x, y) = place(along[v], cross[v]);
            let (w, h) = if across { (sizes[v].1, sizes[v].0) } else { sizes[v] };
            Node {
                id: id.clone(),
                label: text.clone(),
                shape: *shape,
                x,
                y,
                w,
                h,
                rule: 0,
                style: graph.node_styles.get(v).copied().unwrap_or_default(),
            }
        })
        .collect();
    // How far from its centre an edge may leave a node's face towards the
    // next rank: off the flat part of the face, else at its tip.
    let reach = |v: usize| -> f32 {
        let (c, a) = sizes[v];
        match graph.nodes[v].2 {
            Shape::Rect | Shape::Round | Shape::Cylinder => 0.35 * c,
            Shape::Hexagon | Shape::Slant if !across => (0.35 * c - 12.0).max(0.0),
            Shape::Stadium if !across => (0.4 * (c - a)).max(0.0),
            _ => 0.0,
        }
    };
    // Spread multiple edges leaving or entering the same face evenly in neighbour order.
    let mut out_slots: Vec<Vec<(usize, f32, f32)>> = vec![Vec::new(); n];
    let mut in_slots: Vec<Vec<(usize, f32, f32)>> = vec![Vec::new(); n];
    for (ci, path) in chains.iter().enumerate() {
        let (first, second, last, before) = (path[0], path[1], path[path.len() - 1], path[path.len() - 2]);
        out_slots[first].push((ci, cross[second], cross[last]));
        in_slots[last].push((ci, cross[before], cross[first]));
    }
    let mut out_offset = vec![None; chains.len()];
    let mut in_offset = vec![None; chains.len()];
    for v in 0..n {
        let r = reach(v);
        if r > 0.0 && out_slots[v].len() >= 2 {
            out_slots[v].sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0)));
            let m = out_slots[v].len() as f32;
            for (j, &(ci, _, _)) in out_slots[v].iter().enumerate() {
                out_offset[ci] = Some(r * (2.0 * (j as f32 + 0.5) / m - 1.0));
            }
        }
        if r > 0.0 && in_slots[v].len() >= 2 {
            in_slots[v].sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0)));
            let m = in_slots[v].len() as f32;
            for (j, &(ci, _, _)) in in_slots[v].iter().enumerate() {
                in_offset[ci] = Some(r * (2.0 * (j as f32 + 0.5) / m - 1.0));
            }
        }
    }
    // Edge points: straight through every rank, diagonal only in the gaps
    // between ranks, where there are no nodes. `gaps` are the indices of
    // points that start a gap's segment.
    let mut edges = Vec::new();
    let mut chain = chains.into_iter().enumerate();
    for (k, e) in graph.edges.iter().enumerate() {
        let (mut points, gaps) = if e.0 == e.1 {
            let node = &nodes[e.0];
            let (x, y, w, h) = (node.x, node.y, node.w / 2.0, node.h / 2.0);
            (vec![(x + w, y - h / 2.0), (x + w + 22.0, y - h / 2.0), (x + w + 22.0, y + h / 2.0), (x + w, y + h / 2.0)], vec![1])
        } else {
            let (ci, path) = chain.next().unwrap_or((0, Vec::new()));
            let (first, second, last, before) = (path[0], path[1], path[path.len() - 1], path[path.len() - 2]);
            let mut points: Vec<(f32, f32)> = Vec::new();
            let mut gaps = Vec::new();
            let half = all_size[first].1 / 2.0;
            let c = cross[first]
                + out_offset[ci].unwrap_or_else(|| {
                    let slope = (cross[second] - cross[first]) * half / (along[second] - along[first]).max(1.0);
                    slope.clamp(-reach(first), reach(first))
                });
            points.push(place(along[first] + half, c));
            let hi = bands[all_rank[first]].1;
            if hi - (along[first] + half) > 0.5 {
                points.push(place(hi, c));
            }
            for &v in &path[1..path.len() - 1] {
                gaps.push(points.len() - 1);
                let (lo, hi) = bands[all_rank[v]];
                points.push(place(lo, cross[v]));
                points.push(place(hi, cross[v]));
            }
            gaps.push(points.len() - 1);
            let half = all_size[last].1 / 2.0;
            let c = cross[last]
                + in_offset[ci].unwrap_or_else(|| {
                    let slope = (cross[before] - cross[last]) * half / (along[last] - along[before]).max(1.0);
                    slope.clamp(-reach(last), reach(last))
                });
            let lo = bands[all_rank[last]].0;
            if along[last] - half - lo > 0.5 {
                points.push(place(lo, c));
            }
            points.push(place(along[last] - half, c));
            (points, gaps)
        };
        let label_at = {
            let s = gaps[(gaps.len() - 1) / 2];
            let (a, b) = (points[s], points[s + 1]);
            ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
        };
        if reversed[k] && e.0 != e.1 {
            points.reverse();
        }
        edges.push(Edge { points, label: e.2.clone(), label_at, line: e.3, head: e.4, both: e.5 });
    }
    // Edges between the same two nodes side by side, not on top of each other.
    for (k, e) in graph.edges.iter().enumerate() {
        let pair = (e.0.min(e.1), e.0.max(e.1));
        let twins: Vec<usize> = graph.edges.iter().enumerate().filter(|(_, f)| f.0 != f.1 && (f.0.min(f.1), f.0.max(f.1)) == pair).map(|(i, _)| i).collect();
        if twins.len() < 2 {
            continue;
        }
        let rank = twins.iter().position(|&i| i == k).unwrap() as f32 - (twins.len() - 1) as f32 / 2.0;
        let (a, b) = (&nodes[pair.0], &nodes[pair.1]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / length * 16.0 * rank, dx / length * 16.0 * rank);
        let edge: &mut Edge = &mut edges[k];
        for p in &mut edge.points {
            *p = (p.0 + nx, p.1 + ny);
        }
        edge.label_at = (edge.label_at.0 + nx * 2.0, edge.label_at.1 + ny * 2.0);
    }
    let mut group_rects = vec![(f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY); graph.groups.len()];
    for g in (0..graph.groups.len()).rev() {
        if !active[g] {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = group_rects[g];
        for &v in &graph.groups[g].1 {
            x0 = x0.min(nodes[v].x - nodes[v].w / 2.0);
            y0 = y0.min(nodes[v].y - nodes[v].h / 2.0);
            x1 = x1.max(nodes[v].x + nodes[v].w / 2.0);
            y1 = y1.max(nodes[v].y + nodes[v].h / 2.0);
        }
        let (tw, th) = title_size[g];
        x0 -= GROUP_PAD;
        y0 -= GROUP_PAD + th;
        x1 = (x1 + GROUP_PAD).max(x0 + tw + 12.0);
        y1 += GROUP_PAD;
        group_rects[g] = (x0, y0, x1, y1);
        if let Some(p) = graph.groups[g].2 {
            let r = &mut group_rects[p];
            *r = (r.0.min(x0), r.1.min(y0), r.2.max(x1), r.3.max(y1));
        }
    }
    // Route edges with subgraph endpoints between their final box borders.
    let ep_rect = |ep: Endpoint| -> (f32, f32, f32, f32) {
        match ep {
            Endpoint::Node(v) => {
                let n = &nodes[v];
                (n.x - n.w / 2.0, n.y - n.h / 2.0, n.x + n.w / 2.0, n.y + n.h / 2.0)
            }
            Endpoint::Group(g) => group_rects[g],
        }
    };
    for (k, (from, to, text, line, head, both)) in graph.group_edges.iter().enumerate() {
        let (mut points, mut label_at) = connect_rects(ep_rect(*from), ep_rect(*to), from == to);
        let pair = ((*from).min(*to), (*from).max(*to));
        let twins: Vec<usize> = graph.group_edges.iter().enumerate().filter(|(_, f)| f.0 != f.1 && (f.0.min(f.1), f.0.max(f.1)) == pair).map(|(i, _)| i).collect();
        if twins.len() >= 2 && points.len() == 2 {
            let slot = twins.iter().position(|&i| i == k).unwrap() as f32 - (twins.len() - 1) as f32 / 2.0;
            let (dx, dy) = (points[1].0 - points[0].0, points[1].1 - points[0].1);
            let len = (dx * dx + dy * dy).sqrt().max(1e-3);
            let (nx, ny) = (-dy / len * 16.0 * slot, dx / len * 16.0 * slot);
            for p in &mut points {
                *p = (p.0 + nx, p.1 + ny);
            }
            label_at = (label_at.0 + nx * 2.0, label_at.1 + ny * 2.0);
        }
        edges.push(Edge { points, label: text.clone(), label_at, line: *line, head: *head, both: *both });
    }
    let groups: Vec<Group> = graph
        .groups
        .iter()
        .enumerate()
        .filter(|&(g, _)| active[g])
        .map(|(g, (title, _, _))| Group {
            title: title.clone(),
            rect: group_rects[g],
            style: graph.group_styles.get(g).copied().unwrap_or_default(),
        })
        .collect();
    place_edge_labels(&mut edges, &nodes, &groups, across, measure);
    let (mut w, mut h) = if across { (length, width) } else { (width, length) };
    w += 2.0 * margin;
    h += 2.0 * margin;
    // Groups, self-loops and edge labels may reach past the nodes.
    let mut min = (f32::INFINITY, f32::INFINITY);
    for n in &nodes {
        min = (min.0.min(n.x - n.w / 2.0), min.1.min(n.y - n.h / 2.0));
        w = w.max(n.x + n.w / 2.0 + margin);
        h = h.max(n.y + n.h / 2.0 + margin);
    }
    for g in &groups {
        min = (min.0.min(g.rect.0), min.1.min(g.rect.1));
        w = w.max(g.rect.2 + margin);
        h = h.max(g.rect.3 + margin);
    }
    for e in &edges {
        if e.line == Line::Invisible {
            continue;
        }
        for p in &e.points {
            min = (min.0.min(p.0), min.1.min(p.1));
            w = w.max(p.0 + margin);
            h = h.max(p.1 + margin);
        }
        if !e.label.is_empty() {
            let (lw, lh) = measure(&e.label);
            min = (min.0.min(e.label_at.0 - lw / 2.0 - 2.0), min.1.min(e.label_at.1 - lh / 2.0 - 2.0));
            w = w.max(e.label_at.0 + lw / 2.0 + 2.0 + margin);
            h = h.max(e.label_at.1 + lh / 2.0 + 2.0 + margin);
        }
    }
    let mut flow = Flow { title: String::new(), nodes, edges, groups, size: (w, h) };
    if min.0.is_finite() && (min.0 < margin || min.1 < margin) {
        let (dx, dy) = ((margin - min.0).max(0.0), (margin - min.1).max(0.0));
        for n in &mut flow.nodes {
            n.x += dx;
            n.y += dy;
        }
        for e in &mut flow.edges {
            for p in &mut e.points {
                p.0 += dx;
                p.1 += dy;
            }
            e.label_at = (e.label_at.0 + dx, e.label_at.1 + dy);
        }
        for g in &mut flow.groups {
            g.rect = (g.rect.0 + dx, g.rect.1 + dy, g.rect.2 + dx, g.rect.3 + dy);
        }
        flow.size = (w + dx, h + dy);
    }
    flow
}

fn overlap_area(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> f32 {
    let x = (a.2.min(b.2) - a.0.max(b.0)).max(0.0);
    let y = (a.3.min(b.3) - a.1.max(b.1)).max(0.0);
    x * y
}

/// Place edge labels on their polylines so they avoid nodes, group titles and
/// each other, then nudge any remaining colliding labels apart.
fn place_edge_labels(edges: &mut [Edge], nodes: &[Node], groups: &[Group], across: bool, measure: Measure) {
    let labeled: Vec<(usize, (f32, f32))> = edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.line != Line::Invisible && !e.label.is_empty() && e.points.len() >= 2)
        .map(|(i, e)| {
            let (w, h) = measure(&e.label);
            (i, (w + 8.0, h + 6.0))
        })
        .collect();
    if labeled.len() < 2 && nodes.is_empty() {
        return;
    }
    let node_rects: Vec<(f32, f32, f32, f32)> = nodes.iter().map(|n| (n.x - n.w / 2.0 - 4.0, n.y - n.h / 2.0 - 4.0, n.x + n.w / 2.0 + 4.0, n.y + n.h / 2.0 + 4.0)).collect();
    let title_rects: Vec<(f32, f32, f32, f32)> = groups
        .iter()
        .filter(|g| !g.title.is_empty())
        .map(|g| {
            let (tw, th) = measure(&g.title);
            (g.rect.0 + 2.0, g.rect.1 + 1.0, g.rect.0 + tw + 10.0, g.rect.1 + th + 6.0)
        })
        .collect();
    // Place shorter edges first (fewer segments) so longer edges pick free spans.
    let mut order: Vec<usize> = (0..labeled.len()).collect();
    order.sort_by_key(|&k| (edges[labeled[k].0].points.len(), k));
    let mut placed: Vec<(usize, (f32, f32, f32, f32))> = Vec::with_capacity(labeled.len());
    for &k in &order {
        let (ei, (lw, lh)) = labeled[k];
        let default = edges[ei].label_at;
        let mut candidates = vec![default];
        for seg in edges[ei].points.windows(2) {
            let (dx, dy) = (seg[1].0 - seg[0].0, seg[1].1 - seg[0].1);
            if dx * dx + dy * dy < 400.0 {
                continue;
            }
            for t in [0.5_f32, 0.35, 0.65, 0.25, 0.75] {
                candidates.push((seg[0].0 + dx * t, seg[0].1 + dy * t));
            }
        }
        let mut best = default;
        let mut best_cost = f32::INFINITY;
        for (ci, &(cx, cy)) in candidates.iter().enumerate() {
            let r = (cx - lw / 2.0, cy - lh / 2.0, cx + lw / 2.0, cy + lh / 2.0);
            let mut cost = 0.0f32;
            for &(_, pr) in &placed {
                cost += overlap_area(r, pr) * 100.0;
            }
            for &nr in &node_rects {
                cost += overlap_area(r, nr) * 50.0;
            }
            for &tr in &title_rects {
                cost += overlap_area(r, tr) * 20.0;
            }
            let dist = ((cx - default.0).powi(2) + (cy - default.1).powi(2)).sqrt();
            cost += dist * 0.01 + if ci == 0 { 0.0 } else { 0.1 };
            if cost < best_cost {
                best_cost = cost;
                best = (cx, cy);
                if cost == 0.0 {
                    break;
                }
            }
        }
        edges[ei].label_at = best;
        placed.push((ei, (best.0 - lw / 2.0, best.1 - lh / 2.0, best.0 + lw / 2.0, best.1 + lh / 2.0)));
    }
    // Nudge any still-overlapping labels apart along the cross axis.
    let mut boxes: Vec<(usize, f32, f32)> = labeled.iter().map(|&(ei, (lw, lh))| (ei, lw, lh)).collect();
    for _ in 0..12 {
        let mut moved = false;
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (ea, wa, ha) = boxes[i];
                let (eb, wb, hb) = boxes[j];
                let (pa, pb) = (edges[ea].label_at, edges[eb].label_at);
                let ox = (wa + wb) / 2.0 - (pa.0 - pb.0).abs();
                let oy = (ha + hb) / 2.0 - (pa.1 - pb.1).abs();
                if ox > 0.0 && oy > 0.0 {
                    if across {
                        let shift = oy / 2.0 + 1.0;
                        if pa.1 <= pb.1 {
                            edges[ea].label_at.1 -= shift;
                            edges[eb].label_at.1 += shift;
                        } else {
                            edges[ea].label_at.1 += shift;
                            edges[eb].label_at.1 -= shift;
                        }
                    } else {
                        let shift = ox / 2.0 + 1.0;
                        if pa.0 <= pb.0 {
                            edges[ea].label_at.0 -= shift;
                            edges[eb].label_at.0 += shift;
                        } else {
                            edges[ea].label_at.0 += shift;
                            edges[eb].label_at.0 -= shift;
                        }
                    }
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    let _ = &mut boxes;
}

fn layout_with_local_directions(graph: Graph, direction: &str, selected: &[(usize, String)], measure: Measure) -> Flow {
    let n = graph.nodes.len();
    let ng = graph.groups.len();
    let is_ancestor = |anc: usize, mut g: usize| -> bool {
        while let Some(p) = graph.groups[g].2 {
            if p == anc {
                return true;
            }
            g = p;
        }
        false
    };
    // Map each node and group to the collapsed selection index it belongs to, if any.
    let mut node_owner: Vec<Option<usize>> = vec![None; n];
    let mut group_owner: Vec<Option<usize>> = vec![None; ng];
    for (ci, &(g, _)) in selected.iter().enumerate() {
        for &v in &graph.groups[g].1 {
            node_owner[v] = Some(ci);
        }
        group_owner[g] = Some(ci);
        for (h, owner) in group_owner.iter_mut().enumerate() {
            if is_ancestor(g, h) {
                *owner = Some(ci);
            }
        }
    }
    struct Collapsed {
        title: String,
        style: Style,
        proxy_id: String,
        sub_flow: Flow,
        box_origin: (f32, f32),
        box_size: (f32, f32),
    }
    let mut collapsed = Vec::with_capacity(selected.len());
    for (ci, &(g, ref sub_dir)) in selected.iter().enumerate() {
        let mut sub = Graph::default();
        let mut sub_node = vec![None; n];
        for &v in &graph.groups[g].1 {
            sub_node[v] = Some(sub.nodes.len());
            sub.nodes.push(graph.nodes[v].clone());
            sub.fixed.push(graph.fixed.get(v).copied().flatten());
            sub.node_styles.push(graph.node_styles.get(v).copied().unwrap_or_default());
        }
        let mut sub_group = vec![None; ng];
        for h in 0..ng {
            if h != g && group_owner[h] == Some(ci) {
                sub_group[h] = Some(sub.groups.len());
                let members: Vec<usize> = graph.groups[h].1.iter().filter_map(|&v| sub_node[v]).collect();
                let parent = graph.groups[h].2.and_then(|p| if p == g { None } else { sub_group[p] });
                sub.groups.push((graph.groups[h].0.clone(), members, parent));
                sub.group_dirs.push(graph.group_dirs.get(h).cloned().flatten());
                sub.group_styles.push(graph.group_styles.get(h).copied().unwrap_or_default());
            }
        }
        for (a, b, text, line, head, both) in &graph.edges {
            if let (Some(sa), Some(sb)) = (sub_node[*a], sub_node[*b]) {
                sub.edges.push((sa, sb, text.clone(), *line, *head, *both));
            }
        }
        let sub_ep = |ep: Endpoint| -> Option<Endpoint> {
            match ep {
                Endpoint::Node(v) => sub_node[v].map(Endpoint::Node),
                Endpoint::Group(h) if h != g => sub_group[h].map(Endpoint::Group),
                Endpoint::Group(_) => None,
            }
        };
        for (a, b, text, line, head, both) in &graph.group_edges {
            if let (Some(sa), Some(sb)) = (sub_ep(*a), sub_ep(*b)) {
                sub.group_edges.push((sa, sb, text.clone(), *line, *head, *both));
            }
        }
        let sub_flow = layout(sub, sub_dir, measure);
        let (mut cx0, mut cy0, mut cx1, mut cy1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for node in &sub_flow.nodes {
            cx0 = cx0.min(node.x - node.w / 2.0);
            cy0 = cy0.min(node.y - node.h / 2.0);
            cx1 = cx1.max(node.x + node.w / 2.0);
            cy1 = cy1.max(node.y + node.h / 2.0);
        }
        for grp in &sub_flow.groups {
            cx0 = cx0.min(grp.rect.0);
            cy0 = cy0.min(grp.rect.1);
            cx1 = cx1.max(grp.rect.2);
            cy1 = cy1.max(grp.rect.3);
        }
        for edge in &sub_flow.edges {
            if edge.line != Line::Invisible {
                for &(x, y) in &edge.points {
                    cx0 = cx0.min(x);
                    cy0 = cy0.min(y);
                    cx1 = cx1.max(x);
                    cy1 = cy1.max(y);
                }
            }
        }
        let (tw, th) = measure(&graph.groups[g].0);
        let bx0 = cx0 - GROUP_PAD;
        let by0 = cy0 - GROUP_PAD - th;
        let bx1 = (cx1 + GROUP_PAD).max(bx0 + tw + 12.0);
        let by1 = cy1 + GROUP_PAD;
        collapsed.push(Collapsed {
            title: graph.groups[g].0.clone(),
            style: graph.group_styles.get(g).copied().unwrap_or_default(),
            proxy_id: format!("\0group{g}"),
            sub_flow,
            box_origin: (bx0, by0),
            box_size: (bx1 - bx0, by1 - by0),
        });
    }
    let mut parent = Graph::default();
    let mut parent_node = vec![None; n];
    for v in 0..n {
        if node_owner[v].is_none() {
            parent_node[v] = Some(parent.nodes.len());
            parent.nodes.push(graph.nodes[v].clone());
            parent.fixed.push(graph.fixed.get(v).copied().flatten());
            parent.node_styles.push(graph.node_styles.get(v).copied().unwrap_or_default());
        }
    }
    let mut proxy_node = Vec::with_capacity(collapsed.len());
    for c in &collapsed {
        proxy_node.push(parent.nodes.len());
        parent.nodes.push((c.proxy_id.clone(), String::new(), Shape::Rect));
        parent.fixed.push(Some(c.box_size));
        parent.node_styles.push(Style::default());
    }
    let mut parent_group = vec![None; ng];
    for h in 0..ng {
        if group_owner[h].is_none() {
            parent_group[h] = Some(parent.groups.len());
            let mut members = Vec::new();
            for &v in &graph.groups[h].1 {
                let pv = match node_owner[v] {
                    Some(ci) => proxy_node[ci],
                    None => parent_node[v].unwrap(),
                };
                if !members.contains(&pv) {
                    members.push(pv);
                }
            }
            let p = graph.groups[h].2.and_then(|p| parent_group[p]);
            parent.groups.push((graph.groups[h].0.clone(), members, p));
            parent.group_dirs.push(graph.group_dirs.get(h).cloned().flatten());
            parent.group_styles.push(graph.group_styles.get(h).copied().unwrap_or_default());
        }
    }
    // Cross-boundary edges targeting an internal node of a collapsed subgraph
    // are replaced by an invisible proxy edge during parent layout and routed
    // to the expanded node rects afterwards.
    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
    enum Target {
        Node(String),
        CollapsedBox(usize),
        ParentGroup(usize),
    }
    let map_ep = |ep: Endpoint| -> (Endpoint, Target, bool) {
        match ep {
            Endpoint::Node(v) => match node_owner[v] {
                Some(ci) => (Endpoint::Node(proxy_node[ci]), Target::Node(graph.nodes[v].0.clone()), true),
                None => (Endpoint::Node(parent_node[v].unwrap()), Target::Node(graph.nodes[v].0.clone()), false),
            },
            Endpoint::Group(h) => match group_owner[h] {
                Some(ci) => (Endpoint::Node(proxy_node[ci]), Target::CollapsedBox(ci), false),
                None => (Endpoint::Group(parent_group[h].unwrap()), Target::ParentGroup(parent_group[h].unwrap()), false),
            },
        }
    };
    let mut cross_edges: Vec<(Target, Target, String, Line, Head, bool)> = Vec::new();
    let mut node_placeholder: Vec<bool> = Vec::new();
    let mut group_placeholder: Vec<bool> = Vec::new();
    let mut add_parent_edge = |a: Endpoint, b: Endpoint, text: String, line: Line, head: Head, both: bool, is_cross: bool| {
        let (line, head, both) = if is_cross { (Line::Invisible, Head::None, false) } else { (line, head, both) };
        match (a, b) {
            (Endpoint::Node(u), Endpoint::Node(v)) => {
                parent.edges.push((u, v, text, line, head, both));
                node_placeholder.push(is_cross);
            }
            _ => {
                parent.group_edges.push((a, b, text, line, head, both));
                group_placeholder.push(is_cross);
            }
        }
    };
    for (a, b, text, line, head, both) in &graph.edges {
        if node_owner[*a].is_some() && node_owner[*a] == node_owner[*b] {
            continue;
        }
        let (pa, ta, ca) = map_ep(Endpoint::Node(*a));
        let (pb, tb, cb) = map_ep(Endpoint::Node(*b));
        let is_cross = ca || cb;
        if is_cross {
            cross_edges.push((ta, tb, text.clone(), *line, *head, *both));
        }
        add_parent_edge(pa, pb, text.clone(), *line, *head, *both, is_cross);
    }
    for (a, b, text, line, head, both) in &graph.group_edges {
        let same_owner = match (*a, *b) {
            (Endpoint::Group(ga), Endpoint::Group(gb)) => {
                group_owner[ga].is_some() && group_owner[ga] == group_owner[gb] && !selected.iter().any(|&(g, _)| g == ga || g == gb)
            }
            (Endpoint::Node(v), Endpoint::Group(h)) | (Endpoint::Group(h), Endpoint::Node(v)) => {
                node_owner[v].is_some() && node_owner[v] == group_owner[h] && !selected.iter().any(|&(g, _)| g == h)
            }
            _ => false,
        };
        if same_owner {
            continue;
        }
        let (pa, ta, ca) = map_ep(*a);
        let (pb, tb, cb) = map_ep(*b);
        let is_cross = ca || cb;
        if is_cross {
            cross_edges.push((ta, tb, text.clone(), *line, *head, *both));
        }
        add_parent_edge(pa, pb, text.clone(), *line, *head, *both, is_cross);
    }
    // Tag kept parent groups by index in `parent.groups` so Target::ParentGroup finds them.
    let active_parent_groups: Vec<usize> = parent.groups.iter().enumerate().filter(|(_, (_, m, _))| !m.is_empty()).map(|(i, _)| i).collect();
    let mut flow = layout(parent, direction, measure);
    // Remove invisible placeholder edges created for cross_edges.
    node_placeholder.extend(group_placeholder);
    let mut idx = 0;
    flow.edges.retain(|_| {
        let drop = node_placeholder.get(idx).copied().unwrap_or(false);
        idx += 1;
        !drop
    });
    let mut collapsed_rects = vec![(0.0, 0.0, 0.0, 0.0); collapsed.len()];
    for (ci, c) in collapsed.into_iter().enumerate() {
        let idx = flow.nodes.iter().position(|n| n.id == c.proxy_id).unwrap();
        let proxy = flow.nodes.remove(idx);
        let (rx0, ry0) = (proxy.x - c.box_size.0 / 2.0, proxy.y - c.box_size.1 / 2.0);
        let rect = (rx0, ry0, rx0 + c.box_size.0, ry0 + c.box_size.1);
        collapsed_rects[ci] = rect;
        let (dx, dy) = (rx0 - c.box_origin.0, ry0 - c.box_origin.1);
        flow.groups.push(Group { title: c.title, rect, style: c.style });
        for mut g in c.sub_flow.groups {
            g.rect = (g.rect.0 + dx, g.rect.1 + dy, g.rect.2 + dx, g.rect.3 + dy);
            flow.groups.push(g);
        }
        for mut node in c.sub_flow.nodes {
            node.x += dx;
            node.y += dy;
            flow.nodes.push(node);
        }
        for mut edge in c.sub_flow.edges {
            for p in &mut edge.points {
                p.0 += dx;
                p.1 += dy;
            }
            edge.label_at = (edge.label_at.0 + dx, edge.label_at.1 + dy);
            flow.edges.push(edge);
        }
    }
    let target_rect = |t: &Target| -> (f32, f32, f32, f32) {
        match t {
            Target::Node(id) => {
                let n = flow.nodes.iter().find(|n| n.id == *id).unwrap();
                (n.x - n.w / 2.0, n.y - n.h / 2.0, n.x + n.w / 2.0, n.y + n.h / 2.0)
            }
            Target::CollapsedBox(ci) => collapsed_rects[*ci],
            Target::ParentGroup(pg) => {
                let gi = active_parent_groups.iter().position(|&i| i == *pg).unwrap();
                flow.groups[gi].rect
            }
        }
    };
    for (k, (from, to, text, line, head, both)) in cross_edges.iter().enumerate() {
        let (mut points, mut label_at) = connect_rects(target_rect(from), target_rect(to), from == to);
        let pair = (from.min(to), from.max(to));
        let twins: Vec<usize> = cross_edges.iter().enumerate().filter(|(_, f)| f.0 != f.1 && ((&f.0).min(&f.1), (&f.0).max(&f.1)) == pair).map(|(i, _)| i).collect();
        if twins.len() >= 2 && points.len() == 2 {
            let slot = twins.iter().position(|&i| i == k).unwrap() as f32 - (twins.len() - 1) as f32 / 2.0;
            let (dx, dy) = (points[1].0 - points[0].0, points[1].1 - points[0].1);
            let len = (dx * dx + dy * dy).sqrt().max(1e-3);
            let (nx, ny) = (-dy / len * 16.0 * slot, dx / len * 16.0 * slot);
            for p in &mut points {
                *p = (p.0 + nx, p.1 + ny);
            }
            label_at = (label_at.0 + nx * 2.0, label_at.1 + ny * 2.0);
        }
        flow.edges.push(Edge { points, label: text.clone(), label_at, line: *line, head: *head, both: *both });
    }
    flow
}

/// Message arrows, longest first.
const ARROWS: [(&str, bool, Head); 8] = [
    ("-->>", true, Head::Arrow),
    ("->>", false, Head::Arrow),
    ("--x", true, Head::Cross),
    ("-x", false, Head::Cross),
    ("--)", true, Head::Circle),
    ("-)", false, Head::Circle),
    ("-->", true, Head::None),
    ("->", false, Head::None),
];

/// A frame not yet closed: its step, top, kind, label, `else` sections, and
/// the horizontal extent of what is inside it so far.
type Open = (usize, f32, String, String, Vec<(f32, String)>, f32, f32);

fn sequence(lines: &[&str], measure: Measure) -> Sequence {
    #[derive(Debug, Clone, Copy)]
    enum NoteSide {
        Left,
        Right,
        Over,
    }
    #[derive(Debug)]
    enum Raw {
        Message(usize, usize, String, bool, Head, bool, bool),
        Activate(usize),
        Deactivate(usize),
        Note(NoteSide, usize, usize, String),
        Open(String, String),
        Section(String),
        Close,
    }
    let mut lanes: Vec<(String, String, bool)> = Vec::new();
    let lane = |name: &str, lanes: &mut Vec<(String, String, bool)>| -> usize {
        let name = name.trim();
        lanes.iter().position(|(id, _, _)| id == name).unwrap_or_else(|| {
            lanes.push((name.to_string(), name.to_string(), false));
            lanes.len() - 1
        })
    };
    let mut raw = Vec::new();
    let mut title = String::new();
    let mut numbered = false;
    let mut number = 0;
    let mut raw_boxes: Vec<(String, Style, Vec<usize>)> = Vec::new();
    let mut open_box: Option<usize> = None;
    for line in lines {
        let word = line.split_whitespace().next().unwrap_or("");
        match word {
            "participant" | "actor" => {
                let rest = line[word.len()..].trim();
                let (id, shown) = rest.split_once(" as ").unwrap_or((rest, rest));
                let at = lane(id, &mut lanes);
                lanes[at].1 = label(shown);
                lanes[at].2 = word == "actor";
                if let Some(b) = open_box
                    && !raw_boxes[b].2.contains(&at)
                {
                    raw_boxes[b].2.push(at);
                }
                continue;
            }
            "autonumber" => {
                numbered = true;
                continue;
            }
            "title" => {
                title = line[word.len()..].trim().trim_start_matches(':').trim().to_string();
                continue;
            }
            "box" => {
                let rest = line[word.len()..].trim();
                let (mut style, mut btitle) = (Style::default(), rest);
                if let Some((first, after)) = rest.split_once(char::is_whitespace) {
                    if let Some(rgb) = css_color(first) {
                        style.fill = Some(rgb);
                        btitle = after.trim();
                    } else if first.eq_ignore_ascii_case("transparent") {
                        btitle = after.trim();
                    }
                } else if let Some(rgb) = css_color(rest) {
                    style.fill = Some(rgb);
                    btitle = "";
                }
                raw_boxes.push((label(btitle), style, Vec::new()));
                open_box = Some(raw_boxes.len() - 1);
                continue;
            }
            "activate" => {
                let id = line[word.len()..].trim();
                if !id.is_empty() {
                    raw.push(Raw::Activate(lane(id, &mut lanes)));
                }
                continue;
            }
            "deactivate" => {
                let id = line[word.len()..].trim();
                if !id.is_empty() {
                    raw.push(Raw::Deactivate(lane(id, &mut lanes)));
                }
                continue;
            }
            "loop" | "alt" | "opt" | "par" | "critical" | "break" | "rect" => {
                raw.push(Raw::Open(word.to_string(), line[word.len()..].trim().to_string()));
                continue;
            }
            "else" | "and" | "option" => {
                raw.push(Raw::Section(line[word.len()..].trim().to_string()));
                continue;
            }
            "end" => {
                if open_box.is_some() {
                    open_box = None;
                } else {
                    raw.push(Raw::Close);
                }
                continue;
            }
            _ => {}
        }
        if word.eq_ignore_ascii_case("note") {
            let Some((place, text)) = line.split_once(':') else { continue };
            let place = place[4..].trim();
            let lower = place.to_ascii_lowercase();
            let (side, names) = if lower.starts_with("left of") {
                (NoteSide::Left, place[7..].trim())
            } else if lower.starts_with("right of") {
                (NoteSide::Right, place[8..].trim())
            } else if lower.starts_with("over") {
                (NoteSide::Over, place[4..].trim())
            } else {
                (NoteSide::Over, place)
            };
            let ids: Vec<usize> = names.split(',').filter(|n| !n.trim().is_empty()).map(|n| lane(n, &mut lanes)).collect();
            let Some(&first) = ids.first() else { continue };
            let last = *ids.last().unwrap();
            raw.push(Raw::Note(side, first.min(last), first.max(last), label(text)));
            continue;
        }
        let found = ARROWS.iter().filter_map(|(arrow, dashed, head)| line.find(arrow).map(|i| (i, *arrow, *dashed, *head))).min_by_key(|(i, a, _, _)| (*i, usize::MAX - a.len()));
        if let Some((at, arrow, dashed, head)) = found {
            let from = &line[..at];
            let after_arrow = &line[at + arrow.len()..];
            let act_to = after_arrow.starts_with('+');
            let deact_from = after_arrow.starts_with('-');
            let rest = after_arrow.trim_start_matches(['+', '-']);
            let (to, text) = rest.split_once(':').unwrap_or((rest, ""));
            let (from, to) = (lane(from, &mut lanes), lane(to, &mut lanes));
            let mut text = label(text);
            if numbered {
                number += 1;
                text = format!("{number}. {text}");
            }
            raw.push(Raw::Message(from, to, text, dashed, head, act_to, deact_from));
        }
    }
    let widest = raw
        .iter()
        .filter_map(|r| match r {
            Raw::Message(a, b, t, ..) if a != b => Some(measure(t).0 / (a.abs_diff(*b)) as f32),
            _ => None,
        })
        .fold(0.0, f32::max);
    let boxes: Vec<(f32, f32)> = lanes.iter().map(|(_, shown, _)| { let (w, h) = measure(shown); (w + 24.0, h + 16.0) }).collect();
    let head = boxes.iter().map(|b| b.1).fold(30.0, f32::max);
    let spacing = (widest + 40.0).clamp(boxes.iter().map(|b| b.0).fold(0.0, f32::max) + 30.0, 420.0).max(120.0);
    let margin = 16.0 + boxes.first().map_or(0.0, |b| b.0 / 2.0);
    let xs: Vec<f32> = (0..lanes.len()).map(|i| margin + i as f32 * spacing).collect();
    let box_pad = raw_boxes
        .iter()
        .filter(|(_, _, m)| !m.is_empty())
        .map(|(t, _, _)| if t.is_empty() { 10.0 } else { measure(t).1 + 14.0 })
        .fold(0.0_f32, f32::max);
    let title_h = if title.is_empty() { 0.0 } else { measure(&title).1 + 12.0 };
    let top = title_h + box_pad;
    let mut y = top + head + 24.0;
    let mut steps = Vec::new();
    let mut frames: Vec<Open> = Vec::new();
    let mut active_stacks: Vec<Vec<f32>> = vec![Vec::new(); lanes.len()];
    let mut activations: Vec<(f32, f32, f32)> = Vec::new();
    let mut last_y = y;
    let touch = |frames: &mut Vec<Open>, x0: f32, x1: f32| {
        for f in frames.iter_mut() {
            f.5 = f.5.min(x0);
            f.6 = f.6.max(x1);
        }
    };
    for r in raw {
        match r {
            Raw::Message(a, b, text, dashed, head, act_to, deact_from) => {
                let (tw, th) = measure(&text);
                if a == b {
                    y += th + 8.0;
                    last_y = y;
                    steps.push(Step::Loop { x: xs[a], y, text, dashed });
                    touch(&mut frames, xs[a] - 20.0, xs[a] + (44.0 + tw + 8.0).max(60.0));
                    y += 34.0;
                } else {
                    y += th + 6.0;
                    last_y = y;
                    steps.push(Step::Message { from: xs[a], to: xs[b], y, text, dashed, head });
                    touch(&mut frames, xs[a.min(b)] - 20.0, xs[a.max(b)] + 20.0);
                    y += 16.0;
                }
                if act_to {
                    active_stacks[b].push(last_y);
                }
                if deact_from && let Some(y0) = active_stacks[a].pop() {
                    let depth = active_stacks[a].len() as f32;
                    activations.push((xs[a] + depth * 4.0, y0, last_y.max(y0 + 14.0)));
                }
            }
            Raw::Activate(l) => {
                active_stacks[l].push(last_y);
            }
            Raw::Deactivate(l) => {
                if let Some(y0) = active_stacks[l].pop() {
                    let depth = active_stacks[l].len() as f32;
                    activations.push((xs[l] + depth * 4.0, y0, last_y.max(y0 + 14.0)));
                }
            }
            Raw::Note(side, a, b, text) => {
                let (tw, th) = measure(&text);
                let w = tw + 16.0;
                let (x0, x1) = match side {
                    NoteSide::Left => (xs[a] - 12.0 - w, xs[a] - 12.0),
                    NoteSide::Right => (xs[b] + 12.0, xs[b] + 12.0 + w),
                    NoteSide::Over if a == b => (xs[a] - w / 2.0, xs[a] + w / 2.0),
                    NoteSide::Over => {
                        let mid = (xs[a] + xs[b]) / 2.0;
                        let half = ((xs[b] - xs[a]) / 2.0 + 20.0).max(w / 2.0);
                        (mid - half, mid + half)
                    }
                };
                steps.push(Step::Note { rect: (x0, y, x1, y + th + 12.0), text });
                touch(&mut frames, x0 - 6.0, x1 + 6.0);
                y += th + 22.0;
            }
            Raw::Open(kind, text) => {
                frames.push((steps.len(), y, kind, label(&text), Vec::new(), f32::INFINITY, f32::NEG_INFINITY));
                steps.push(Step::Note { rect: (0.0, 0.0, 0.0, 0.0), text: String::new() });
                y += measure(&text).1 + 18.0;
            }
            Raw::Section(text) => {
                if let Some(f) = frames.last_mut() {
                    f.4.push((y, label(&text)));
                }
                y += measure(&text).1 + 14.0;
            }
            Raw::Close => {
                if let Some((at, top, kind, text, sections, x0, x1)) = frames.pop() {
                    let (x0, mut x1) = if x0.is_finite() {
                        (x0 - 8.0, x1 + 8.0)
                    } else {
                        let left = xs.first().copied().unwrap_or(52.0);
                        let right = xs.last().copied().unwrap_or(left + 40.0);
                        (left - 40.0, right + 40.0)
                    };
                    let header_w = measure(&kind).0 + if text.is_empty() { 16.0 } else { measure(&text).0 + 36.0 };
                    x1 = x1.max(x0 + header_w);
                    steps[at] = Step::Frame { rect: (x0, top, x1, y + 6.0), kind, label: text, sections };
                    touch(&mut frames, x0 - 6.0, x1 + 6.0);
                    y += 16.0;
                }
            }
        }
    }
    // Close any activations left open at the end of the diagram.
    for (l, stack) in active_stacks.into_iter().enumerate() {
        for (depth, y0) in stack.into_iter().enumerate() {
            activations.push((xs[l] + depth as f32 * 4.0, y0, y.max(y0 + 14.0)));
        }
    }
    // Frames never closed are dropped.
    steps.retain(|s| !matches!(s, Step::Note { rect, .. } if rect.2 == 0.0 && rect.3 == 0.0));
    let mut lanes: Vec<Lane> = lanes
        .into_iter()
        .zip(&xs)
        .zip(&boxes)
        .map(|(((_, shown, actor), &x), &(w, _))| Lane { label: shown, x, w, actor })
        .collect();
    let total_h = y + 16.0 + head + 12.0;
    let mut seq_boxes: Vec<Group> = raw_boxes
        .into_iter()
        .filter(|(_, _, m)| !m.is_empty())
        .map(|(btitle, style, members)| {
            let x0 = members.iter().map(|&l| lanes[l].x - lanes[l].w / 2.0).fold(f32::INFINITY, f32::min) - 10.0;
            let x1 = members.iter().map(|&l| lanes[l].x + lanes[l].w / 2.0).fold(f32::NEG_INFINITY, f32::max) + 10.0;
            let x1 = x1.max(x0 + measure(&btitle).0 + 16.0);
            let y0 = title_h + 2.0;
            Group { title: btitle, rect: (x0, y0, x1, total_h - 4.0), style }
        })
        .collect();
    let min_x = lanes
        .iter()
        .map(|l| l.x - l.w / 2.0)
        .chain(seq_boxes.iter().map(|b| b.rect.0))
        .chain(steps.iter().filter_map(|s| match s {
            Step::Note { rect, .. } | Step::Frame { rect, .. } => Some(rect.0),
            _ => None,
        }))
        .fold(f32::INFINITY, f32::min);
    if min_x.is_finite() && min_x < 12.0 {
        let dx = 12.0 - min_x;
        for l in &mut lanes {
            l.x += dx;
        }
        for b in &mut seq_boxes {
            b.rect.0 += dx;
            b.rect.2 += dx;
        }
        for (x, _, _) in &mut activations {
            *x += dx;
        }
        for s in &mut steps {
            match s {
                Step::Message { from, to, .. } => {
                    *from += dx;
                    *to += dx;
                }
                Step::Loop { x, .. } => *x += dx,
                Step::Note { rect, .. } | Step::Frame { rect, .. } => {
                    rect.0 += dx;
                    rect.2 += dx;
                }
            }
        }
    }
    let width = lanes.last().map_or(0.0, |l| l.x + l.w / 2.0) + 16.0;
    let right = steps
        .iter()
        .map(|s| match s {
            Step::Loop { x, text, .. } => x + (44.0 + measure(text).0 + 12.0).max(70.0),
            Step::Note { rect, .. } | Step::Frame { rect, .. } => rect.2 + 12.0,
            Step::Message { .. } => 0.0,
        })
        .chain(seq_boxes.iter().map(|b| b.rect.2 + 12.0))
        .fold(width, f32::max)
        .max(if title.is_empty() { 0.0 } else { measure(&title).0 + 24.0 });
    Sequence { title, top, lanes, boxes: seq_boxes, activations, steps, head, size: (right, total_h) }
}

/// Width of a Gantt chart's time axis.
const GANTT_WIDTH: f32 = 600.0;
/// Height of a Gantt row.
const GANTT_ROW: f32 = 24.0;

#[derive(Debug)]
pub struct Gantt {
    pub title: String,
    pub size: (f32, f32),
    /// Left edge of the time axis.
    pub axis: f32,
    /// Top and bottom of the rows.
    pub top: f32,
    pub bottom: f32,
    pub bars: Vec<Bar>,
    /// Section names, their first row's top and their last row's bottom.
    pub sections: Vec<(String, f32, f32)>,
    /// x and the date there.
    pub ticks: Vec<(f32, String)>,
    /// x0 and x1 of each run of excluded days.
    pub excluded: Vec<(f32, f32)>,
    /// Today's line, where the axis covers today and `todayMarker` is not `off`.
    pub today: Option<Today>,
}

/// The line at today's date: Mermaid's default is red, 2 px.
#[derive(Debug, PartialEq)]
pub struct Today {
    pub x: f32,
    pub rgb: [u8; 3],
    pub width: f32,
    pub opacity: f32,
}

impl Today {
    /// `todayMarker` CSS such as `stroke-width:5px,stroke:#0f0,opacity:0.5`;
    /// declarations it does not know are ignored.
    fn styled(x: f32, style: &str) -> Today {
        let mut today = Today { x, rgb: [255, 0, 0], width: 2.0, opacity: 1.0 };
        for declaration in style.split([',', ';']) {
            let Some((name, value)) = declaration.split_once(':') else { continue };
            let value = value.trim();
            match name.trim() {
                "stroke" => today.rgb = css_color(value).unwrap_or(today.rgb),
                "stroke-width" => today.width = value.trim_end_matches("px").trim().parse().unwrap_or(today.width),
                "opacity" | "stroke-opacity" => today.opacity = value.parse::<f32>().map_or(today.opacity, |o| o.clamp(0.0, 1.0)),
                _ => {}
            }
        }
        today
    }
}

/// `#rgb`, `#rrggbb` or one of a few CSS names.
fn css_color(text: &str) -> Option<[u8; 3]> {
    let named = [
        ("red", [255, 0, 0]),
        ("green", [0, 128, 0]),
        ("lime", [0, 255, 0]),
        ("blue", [0, 0, 255]),
        ("black", [0, 0, 0]),
        ("white", [255, 255, 255]),
        ("gray", [128, 128, 128]),
        ("grey", [128, 128, 128]),
        ("orange", [255, 165, 0]),
        ("yellow", [255, 255, 0]),
        ("purple", [128, 0, 128]),
        ("cyan", [0, 255, 255]),
        ("magenta", [255, 0, 255]),
        ("pink", [255, 192, 203]),
        ("teal", [0, 128, 128]),
        ("navy", [0, 0, 128]),
        ("gold", [255, 215, 0]),
        ("coral", [255, 127, 80]),
        ("indigo", [75, 0, 130]),
        ("violet", [238, 130, 238]),
        ("brown", [165, 42, 42]),
        ("lightgray", [211, 211, 211]),
        ("lightgrey", [211, 211, 211]),
        ("darkgray", [169, 169, 169]),
        ("darkgrey", [169, 169, 169]),
        ("lightblue", [173, 216, 230]),
        ("lightgreen", [144, 238, 144]),
        ("lightyellow", [255, 255, 224]),
    ];
    if let Some((_, rgb)) = named.iter().find(|(n, _)| text.eq_ignore_ascii_case(n)) {
        return Some(*rgb);
    }
    let hex = text.strip_prefix('#')?;
    let digit = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok();
    match hex.len() {
        3 => Some([digit(0)? * 17, digit(1)? * 17, digit(2)? * 17]),
        6 => Some([digit(0)? * 16 + digit(1)?, digit(2)? * 16 + digit(3)?, digit(4)? * 16 + digit(5)?]),
        _ => None,
    }
}

/// Today in days since 1970-01-01: local time in a browser, UTC elsewhere.
fn today() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        let now = js_sys::Date::new_0();
        now.get_time() / 86_400_000.0 - now.get_timezone_offset() / 1440.0
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() / 86_400.0)
    }
}

/// The days of ticks every `count` `unit`s (`tickInterval`, as d3's
/// `time*.every`: a field such as the day of the month divisible by `count`,
/// weeks from Sundays counted since 1970) within `first..=last`. `None` past
/// 1000 ticks or for an unknown unit.
fn interval_ticks(first: f64, last: f64, count: i64, unit: &str) -> Option<Vec<f64>> {
    const MAX: usize = 1000;
    let (size, every): (f64, fn(i64, i64) -> bool) = match unit {
        "millisecond" => (1.0 / 86_400_000.0, |i, n| i.rem_euclid(1000) % n == 0),
        "second" => (1.0 / 86_400.0, |i, n| i.rem_euclid(60) % n == 0),
        "minute" => (1.0 / 1440.0, |i, n| i.rem_euclid(60) % n == 0),
        "hour" => (1.0 / 24.0, |i, n| i.rem_euclid(24) % n == 0),
        "day" => (1.0, |i, n| (civil_from_days(i).2 - 1) % n == 0),
        // 1970-01-04 was the first Sunday.
        "week" => (1.0, |i, n| (i - 3).rem_euclid(7) == 0 && ((i - 3) / 7 + 1) % n == 0),
        "month" => (1.0, |i, n| civil_from_days(i).2 == 1 && (civil_from_days(i).1 - 1) % n == 0),
        _ => return None,
    };
    let (from, to) = ((first / size - 1e-6).ceil() as i64, (last / size + 1e-6).floor() as i64);
    let rough = match unit {
        "week" => 7.0 * count as f64,
        "month" => 28.0 * count as f64,
        _ => count as f64,
    };
    if count < 1 || (to - from) as f64 / rough > MAX as f64 || to - from > 10_000_000 {
        return None;
    }
    let ticks: Vec<f64> = (from..=to).filter(|&i| every(i, count)).map(|i| i as f64 * size).collect();
    (ticks.len() <= MAX).then_some(ticks)
}

#[derive(Debug)]
pub struct Bar {
    pub label: String,
    /// x0, y0, x1, y1; a milestone has x0 == x1.
    pub rect: (f32, f32, f32, f32),
    pub done: bool,
    pub active: bool,
    pub crit: bool,
    pub milestone: bool,
    pub section: usize,
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Hinnant's
/// days_from_civil).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Year, month and day of a day number (Hinnant's civil_from_days).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// `text` in days by `format`, else as `YYYY-MM-DD` with an optional
/// ` HH:mm`. `format` takes dayjs customParseFormat tokens: `YYYY YY Q M MM
/// MMM MMMM D DD Do H HH h hh a A m mm s ss S SS SSS Z ZZ`, weekdays `d dd
/// ddd dddd` (read, ignored), `X` Unix seconds, `x` milliseconds; `[...]`
/// and other characters are literal. Names are English.
fn gantt_date(text: &str, format: &str) -> Option<f64> {
    formatted_date(text.trim(), format.trim()).or_else(|| iso_date(text))
}

const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const WEEKDAYS: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];

/// The length and index of the name in `names` that `text` starts with,
/// ignoring case: in full, else its first three letters, down to `short`.
fn name_at(text: &str, names: &[&str], short: usize) -> Option<(usize, usize)> {
    let head: String = text.chars().take(9).collect::<String>().to_ascii_lowercase();
    let full = names.iter().enumerate().find(|(_, n)| head.starts_with(*n)).map(|(i, n)| (n.len(), i));
    full.or_else(|| (short..=3).rev().find_map(|k| names.iter().position(|n| head.starts_with(&n[..k])).map(|i| (k, i))))
}

fn formatted_date(text: &str, format: &str) -> Option<f64> {
    match format {
        "X" => return text.parse::<f64>().ok().map(|s| s / 86_400.0),
        "x" => return text.parse::<f64>().ok().map(|ms| ms / 86_400_000.0),
        _ => {}
    }
    // Longest first: (token, least digits, most digits).
    const NUMBERS: [(&str, usize, usize); 18] = [
        ("YYYY", 4, 4),
        ("SSS", 3, 3),
        ("YY", 2, 2),
        ("MM", 2, 2),
        ("DD", 2, 2),
        ("HH", 2, 2),
        ("hh", 2, 2),
        ("mm", 2, 2),
        ("ss", 2, 2),
        ("SS", 2, 2),
        ("Q", 1, 1),
        ("M", 1, 2),
        ("D", 1, 2),
        ("H", 1, 2),
        ("h", 1, 2),
        ("m", 1, 2),
        ("s", 1, 2),
        ("S", 1, 1),
    ];
    let (mut y, mut mo, mut d, mut h, mut mi, mut sec, mut ms) = (1970i64, None, 1i64, 0i64, 0i64, 0i64, 0i64);
    let (mut quarter, mut pm, mut offset) = (None, None, 0i64);
    let (mut rest, mut fmt) = (text, format);
    while let Some(c) = fmt.chars().next() {
        if let Some(literal) = fmt.strip_prefix('[') {
            let close = literal.find(']')?;
            rest = rest.strip_prefix(&literal[..close])?;
            fmt = &literal[close + 1..];
        } else if let Some(after) = fmt.strip_prefix("MMMM").or_else(|| fmt.strip_prefix("MMM")) {
            let (n, i) = name_at(rest, &MONTHS, 3)?;
            mo = Some(i as i64 + 1);
            rest = &rest[n..];
            fmt = after;
        } else if let Some(after) = ["dddd", "ddd", "dd", "d"].iter().find_map(|t| fmt.strip_prefix(t)) {
            // A name, or `d`'s weekday number.
            let n = name_at(rest, &WEEKDAYS, 2).map_or_else(|| rest.bytes().take(1).take_while(u8::is_ascii_digit).count(), |(n, _)| n);
            if n == 0 {
                return None;
            }
            rest = &rest[n..];
            fmt = after;
        } else if let Some(after) = fmt.strip_prefix(['A', 'a']) {
            pm = Some(match rest.get(..2)?.to_ascii_lowercase().as_str() {
                "am" => false,
                "pm" => true,
                _ => return None,
            });
            rest = &rest[2..];
            fmt = after;
        } else if let Some(after) = fmt.strip_prefix("ZZ").or_else(|| fmt.strip_prefix('Z')) {
            // `+01:00`, `+0100` or `Z`.
            let n = rest.find(|c: char| !(c.is_ascii_digit() || matches!(c, '+' | '-' | ':' | 'Z'))).unwrap_or(rest.len());
            let zone = rest[..n].replace(':', "");
            if zone != "Z" {
                let sign = match zone.as_bytes().first() {
                    Some(b'+') => 1,
                    Some(b'-') => -1,
                    _ => return None,
                };
                let hhmm: i64 = zone.get(1..5)?.parse().ok()?;
                offset = sign * (hhmm / 100 * 60 + hhmm % 100);
            }
            rest = &rest[n..];
            fmt = after;
        } else if let Some(&(token, least, most)) = NUMBERS.iter().find(|(t, ..)| fmt.starts_with(t)) {
            let n = rest.bytes().take(most).take_while(u8::is_ascii_digit).count();
            if n < least {
                return None;
            }
            let v: i64 = rest[..n].parse().ok()?;
            match token {
                "YYYY" => y = v,
                // dayjs: 69-99 are 1900s.
                "YY" => y = if v > 68 { 1900 + v } else { 2000 + v },
                "Q" => quarter = Some(v),
                "MM" | "M" => mo = Some(v),
                "DD" | "D" => d = v,
                "HH" | "H" | "hh" | "h" => h = v,
                "mm" | "m" => mi = v,
                "ss" | "s" => sec = v,
                "SSS" => ms = v,
                "SS" => ms = v * 10,
                _ => ms = v * 100,
            }
            rest = &rest[n..];
            fmt = &fmt[token.len()..];
            // `Do`: the day with its ordinal suffix.
            if token.starts_with('D')
                && let Some(after) = fmt.strip_prefix('o')
            {
                rest = ["st", "nd", "rd", "th"].iter().find_map(|s| rest.strip_prefix(s))?;
                fmt = after;
            }
        } else {
            rest = rest.strip_prefix(c)?;
            fmt = &fmt[c.len_utf8()..];
        }
    }
    let mo = mo.or(quarter.map(|q| (q - 1) * 3 + 1)).unwrap_or(1);
    match pm {
        Some(_) if !(1..=12).contains(&h) => return None,
        Some(pm) => h = h % 12 + if pm { 12 } else { 0 },
        None => {}
    }
    if !rest.is_empty() || !(1..=12).contains(&mo) || !(1..=31).contains(&d) || quarter.is_some_and(|q| !(1..=4).contains(&q)) {
        return None;
    }
    let minutes = h * 60 + mi - offset;
    Some(days_from_civil(y, mo, d) as f64 + minutes as f64 / 1440.0 + (sec as f64 + ms as f64 / 1000.0) / 86_400.0)
}

/// `YYYY-MM-DD`, optionally with ` HH:mm`, in days.
fn iso_date(text: &str) -> Option<f64> {
    let (date, time) = text.trim().split_once([' ', 'T']).map_or((text.trim(), ""), |(d, t)| (d, t.trim()));
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut day = days_from_civil(y, m, d) as f64;
    if !time.is_empty() {
        let mut hm = time.split(':').map(|p| p.parse::<f64>().ok());
        day += hm.next()?? / 24.0 + hm.next().flatten().unwrap_or(0.0) / 1440.0;
    }
    Some(day)
}

/// `day` by an `axisFormat`: d3-time-format's `%Y %y %m %d %e %j %b %B %a
/// %A %H %I %M %S %p %%`, `%-x` unpadded; English names.
fn axis_date(day: f64, format: &str) -> String {
    let whole = day.floor() as i64;
    let (y, m, d) = civil_from_days(whole);
    let seconds = ((day - whole as f64) * 86_400.0).round() as i64;
    let (h, mi, s) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    let weekday = WEEKDAYS[(whole + 4).rem_euclid(7) as usize];
    let month = MONTHS[(m - 1) as usize];
    let capital = |name: &str, n: usize| name[..1].to_ascii_uppercase() + &name[1..n.min(name.len())];
    let mut out = String::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut directive = chars.next();
        let padded = directive != Some('-');
        if !padded {
            directive = chars.next();
        }
        let number = |v: i64, width: usize| if padded { format!("{v:0width$}") } else { v.to_string() };
        match directive {
            Some('Y') => out += &y.to_string(),
            Some('y') => out += &number(y.rem_euclid(100), 2),
            Some('m') => out += &number(m, 2),
            Some('d') => out += &number(d, 2),
            Some('e') => out += &if padded { format!("{d:>2}") } else { d.to_string() },
            Some('j') => out += &number(whole - days_from_civil(y, 1, 1) + 1, 3),
            Some('b') => out += &capital(month, 3),
            Some('B') => out += &capital(month, 9),
            Some('a') => out += &capital(weekday, 3),
            Some('A') => out += &capital(weekday, 9),
            Some('H') => out += &number(h, 2),
            Some('I') => out += &number((h + 11) % 12 + 1, 2),
            Some('M') => out += &number(mi, 2),
            Some('S') => out += &number(s, 2),
            Some('p') => out += if h < 12 { "AM" } else { "PM" },
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// `3d`, `1w`, `12h`, `30m`, `90s` in days.
fn gantt_duration(text: &str) -> Option<f64> {
    let text = text.trim();
    let unit = text.chars().last()?;
    let value: f64 = text[..text.len() - unit.len_utf8()].trim().parse().ok()?;
    let days = match unit {
        's' => 1.0 / 86400.0,
        'm' => 1.0 / 1440.0,
        'h' => 1.0 / 24.0,
        'd' => 1.0,
        'w' => 7.0,
        'M' => 30.0,
        'y' => 365.0,
        _ => return None,
    };
    Some(value * days)
}

/// Days a gantt's durations skip: weekdays (0 Sunday) and dates.
#[derive(Default)]
struct Excludes {
    weekdays: [bool; 7],
    days: Vec<i64>,
}

impl Excludes {
    /// `weekends`, weekday names and dates in `format`, by commas or spaces.
    fn parse(text: &str, format: &str) -> Excludes {
        let mut out = Excludes::default();
        for item in text.split([',', ' ']).map(str::trim).filter(|i| !i.is_empty()) {
            let lower = item.to_ascii_lowercase();
            if lower == "weekends" {
                out.weekdays[0] = true;
                out.weekdays[6] = true;
            } else if let Some(at) = WEEKDAYS.iter().position(|n| *n == lower) {
                out.weekdays[at] = true;
            } else if let Some(day) = gantt_date(item, format) {
                out.days.push(day.floor() as i64);
            }
        }
        out
    }

    fn any(&self) -> bool {
        self.weekdays.contains(&true) || !self.days.is_empty()
    }

    /// 1970-01-01 was a Thursday.
    fn excluded(&self, day: i64) -> bool {
        self.weekdays[(day + 4).rem_euclid(7) as usize] || self.days.contains(&day)
    }

    /// `start` plus `days` of days not excluded.
    fn advance(&self, start: f64, days: f64) -> f64 {
        if !self.any() {
            return start + days;
        }
        let (mut at, mut left) = (start, days);
        // Bounded: a week with every day excluded would not end.
        for _ in 0..100_000 {
            if left <= 1e-9 {
                break;
            }
            let day = at.floor();
            if self.excluded(day as i64) {
                at = day + 1.0;
                continue;
            }
            let take = (day + 1.0 - at).min(left);
            at += take;
            left -= take;
        }
        at
    }
}

/// `gantt`: tasks as bars on a time axis of dates in `dateFormat`. A task
/// is `name : [done|active|crit|milestone,]* [id,] [start,] end`; start is
/// a date or `after id ...`, end a date, a duration or `until id`; a task
/// without a start follows the one before. Durations skip `excludes`
/// (`weekends`, weekday names, dates), which are shaded. Ticks follow
/// `axisFormat`, every `tickInterval` (`1day`, `2week`, ...) where given. A
/// line marks `today` unless `todayMarker off`. Fields split at commas, as in
/// Mermaid: a `dateFormat` with a comma cannot work.
fn gantt(lines: &[&str], measure: Measure, today: f64) -> Gantt {
    struct Task {
        label: String,
        id: String,
        start: Option<String>,
        end: String,
        tags: [bool; 4],
        section: usize,
    }
    let mut title = String::new();
    let mut sections: Vec<String> = Vec::new();
    let mut tasks = Vec::new();
    let (mut format, mut excludes, mut axis_format) = (String::from("YYYY-MM-DD"), String::new(), String::new());
    let (mut interval, mut marker) = (None, String::new());
    for line in lines {
        let keyword = line.split_whitespace().next().unwrap_or("");
        if keyword == "tickInterval" {
            let value = line["tickInterval".len()..].trim();
            let digits = value.find(|c: char| !c.is_ascii_digit()).unwrap_or(value.len());
            interval = value[..digits].parse::<i64>().ok().map(|n| (n, value[digits..].to_string()));
            continue;
        }
        if keyword == "todayMarker" {
            marker = line["todayMarker".len()..].trim().to_string();
            continue;
        }
        if keyword == "title" {
            title = line["title".len()..].trim().to_string();
            continue;
        }
        if keyword == "axisFormat" {
            axis_format = line["axisFormat".len()..].trim().to_string();
            continue;
        }
        if keyword == "dateFormat" {
            format = line["dateFormat".len()..].trim().to_string();
            continue;
        }
        if keyword == "excludes" {
            excludes = line["excludes".len()..].trim().to_string();
            continue;
        }
        if keyword == "section" {
            sections.push(line["section".len()..].trim().to_string());
            continue;
        }
        let Some((name, meta)) = line.split_once(':') else {
            continue;
        };
        if [
            "dateFormat", "axisFormat", "tickInterval", "excludes", "includes", "todayMarker", "weekday", "inclusiveEndDates", "topAxis",
            "displayMode", "accTitle", "accDescr", "click",
        ]
        .contains(&keyword)
            || name.trim().is_empty()
        {
            continue;
        }
        let mut fields: Vec<&str> = meta.split(',').map(str::trim).filter(|f| !f.is_empty()).collect();
        let mut tags = [false; 4];
        while let Some(at) = ["done", "active", "crit", "milestone"].iter().position(|t| fields.first() == Some(t)) {
            tags[at] = true;
            fields.remove(0);
        }
        let (id, start, end) = match fields[..] {
            [end] => (String::new(), None, end),
            [start, end] => (String::new(), Some(start.to_string()), end),
            [id, start, end, ..] => (id.to_string(), Some(start.to_string()), end),
            [] => (String::new(), None, "1d"),
        };
        if sections.is_empty() {
            sections.push(String::new());
        }
        tasks.push(Task { label: label(name), id, start, end: end.to_string(), tags, section: sections.len() - 1 });
    }
    let excludes = Excludes::parse(&excludes, &format);
    // Resolved in order: `after` and `until` name tasks before them, or
    // tasks after them resolved in a later pass.
    let mut spans: Vec<Option<(f64, f64)>> = vec![None; tasks.len()];
    for _ in 0..tasks.len().max(1) {
        let mut changed = false;
        for i in 0..tasks.len() {
            if spans[i].is_some() {
                continue;
            }
            let find = |id: &str| tasks.iter().position(|t| t.id == id).and_then(|j| spans[j]);
            let t = &tasks[i];
            let start = match &t.start {
                None => match i {
                    0 => Some(0.0),
                    _ => spans[i - 1].map(|s| s.1),
                },
                Some(s) => match s.strip_prefix("after ") {
                    Some(ids) => ids.split_whitespace().map(find).try_fold(f64::MIN, |m, s| s.map(|s| m.max(s.1))),
                    None => gantt_date(s, &format),
                },
            };
            let Some(start) = start else { continue };
            let end = match t.end.strip_prefix("until ") {
                Some(id) => find(id.trim()).map(|s| s.0),
                None => gantt_date(&t.end, &format).or_else(|| gantt_duration(&t.end).map(|d| excludes.advance(start, d))),
            };
            let end = match end {
                Some(end) => end,
                // A milestone may be just a date.
                None if t.tags[3] => start,
                None => continue,
            };
            spans[i] = Some((start, end.max(start)));
            changed = true;
        }
        if !changed {
            break;
        }
    }
    let known: Vec<(f64, f64)> = spans.iter().flatten().copied().collect();
    let first = known.iter().map(|s| s.0).fold(f64::INFINITY, f64::min);
    let last = known.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
    let (first, last) = if first.is_finite() { (first, last.max(first + 1.0)) } else { (0.0, 1.0) };
    let label_w = tasks.iter().map(|t| measure(&t.label).0).chain(sections.iter().map(|s| measure(s).0)).fold(60.0_f32, f32::max).min(260.0);
    let axis = label_w + 24.0;
    let x = |day: f64| axis + ((day - first) / (last - first)) as f32 * GANTT_WIDTH;
    let top = if title.is_empty() { 8.0 } else { 32.0 };
    let mut y = top;
    let mut bars = Vec::new();
    let mut bands = Vec::new();
    for (s, name) in sections.iter().enumerate() {
        let from = y;
        if !name.is_empty() {
            y += GANTT_ROW;
        }
        for (t, span) in tasks.iter().zip(&spans).filter(|(t, _)| t.section == s) {
            let Some((start, end)) = span else { continue };
            let [done, active, crit, milestone] = t.tags;
            let rect = (x(*start), y + 4.0, if milestone { x(*start) } else { x(*end) }, y + GANTT_ROW - 4.0);
            bars.push(Bar { label: t.label.clone(), rect, done, active, crit, milestone, section: s });
            y += GANTT_ROW;
        }
        bands.push((name.clone(), from, y));
    }
    // A tick every 1, 2, 7, 14, 28 ... days, at most ten, unless `tickInterval` says.
    let span = last - first;
    let given = interval.and_then(|(n, unit)| Some((interval_ticks(first, last, n, &unit)?, unit)));
    let (days, label): (Vec<f64>, &str) = match &given {
        Some((days, unit)) => (days.clone(), match unit.as_str() {
            "millisecond" | "second" => "%H:%M:%S",
            "minute" | "hour" => "%H:%M",
            "month" => "%Y-%m",
            _ => "%m-%d",
        }),
        None => {
            let step = [1.0 / 24.0, 1.0 / 4.0, 1.0, 2.0, 7.0, 14.0, 28.0, 56.0, 91.0, 182.0, 364.0].into_iter().find(|s| span / s <= 10.0).unwrap_or(728.0);
            let mut days = Vec::new();
            let mut day = (first / step).ceil() * step;
            while day <= last + 1e-9 {
                days.push(day);
                day += step;
            }
            (days, match step {
                s if s < 1.0 => "%H:%M",
                s if s >= 91.0 => "%Y-%m",
                _ => "%m-%d",
            })
        }
    };
    let format_of = if axis_format.is_empty() { label } else { axis_format.as_str() };
    let ticks = days.into_iter().map(|day| (x(day), axis_date(day, format_of))).collect();
    // Runs of excluded days, unless they would be too thin to see.
    let mut excluded: Vec<(f32, f32)> = Vec::new();
    if excludes.any() && last - first <= 400.0 {
        for day in first.floor() as i64..last.ceil() as i64 {
            if !excludes.excluded(day) {
                continue;
            }
            let (x0, x1) = (x((day as f64).max(first)), x(((day + 1) as f64).min(last)));
            match excluded.last_mut() {
                Some(run) if (run.1 - x0).abs() < 1e-3 => run.1 = x1,
                _ => excluded.push((x0, x1)),
            }
        }
    }
    let today = (marker != "off" && (first..=last).contains(&today)).then(|| Today::styled(x(today), &marker));
    Gantt { title, size: (axis + GANTT_WIDTH + 24.0, y + 28.0), axis, top, bottom: y, bars, sections: bands, ticks, excluded, today }
}

/// Width of a journey task's column.
const JOURNEY_COLUMN: f32 = 120.0;

#[derive(Debug)]
pub struct Journey {
    pub title: String,
    pub size: (f32, f32),
    /// Name, x0 and x1 of each section's band.
    pub sections: Vec<(String, f32, f32)>,
    pub tasks: Vec<Stage>,
    /// Top and bottom of the score axis: 5 at the top.
    pub scores: (f32, f32),
}

#[derive(Debug)]
pub struct Stage {
    pub label: String,
    /// Centre of the task's column.
    pub x: f32,
    pub score: u8,
    pub actors: String,
    pub section: usize,
}

/// `journey`: tasks left to right under their sections, each at the height
/// of its score (1-5), its actors beneath.
fn journey(lines: &[&str], measure: Measure) -> Journey {
    let mut title = String::new();
    let mut names: Vec<String> = Vec::new();
    let mut tasks = Vec::new();
    for line in lines {
        if let Some(rest) = line.strip_prefix("title") {
            title = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("section") {
            names.push(rest.trim().to_string());
        } else if let Some((label, rest)) = line.split_once(':') {
            let (score, actors) = rest.split_once(':').unwrap_or((rest, ""));
            let score = score.trim().parse::<u8>().unwrap_or(3).clamp(1, 5);
            if names.is_empty() {
                names.push(String::new());
            }
            tasks.push((label.trim().to_string(), score, actors.trim().to_string(), names.len() - 1));
        }
    }
    let column = tasks.iter().map(|t| measure(&t.0).0.max(measure(&t.2).0) + 16.0).fold(JOURNEY_COLUMN, f32::max);
    let top = if title.is_empty() { 8.0 } else { 32.0 };
    let band = top + 24.0;
    let scores = (band + 16.0, band + 16.0 + 4.0 * 28.0);
    let mut sections = Vec::new();
    let mut stages = Vec::new();
    for (s, name) in names.iter().enumerate() {
        let x0 = 12.0 + stages.len() as f32 * column;
        for (label, score, actors, _) in tasks.iter().filter(|t| t.3 == s) {
            let x = 12.0 + (stages.len() as f32 + 0.5) * column;
            stages.push(Stage { label: label.clone(), x, score: *score, actors: actors.clone(), section: s });
        }
        sections.push((name.clone(), x0, 12.0 + stages.len() as f32 * column));
    }
    let width = (24.0 + stages.len() as f32 * column).max(measure(&title).0 + 24.0);
    Journey { title, size: (width, scores.1 + 64.0), sections, tasks: stages, scores }
}

#[derive(Debug)]
pub struct Git {
    pub title: String,
    /// Branch names and their lane's y, in the order they were made.
    pub lanes: Vec<(String, f32)>,
    pub commits: Vec<Commit>,
    /// From and to points of each line: along a lane, or a branch's start
    /// and a merge between lanes.
    pub lines: Vec<((f32, f32), (f32, f32), usize)>,
    pub size: (f32, f32),
}

#[derive(Debug)]
pub struct Commit {
    pub at: (f32, f32),
    pub label: String,
    pub tag: String,
    pub lane: usize,
    pub merge: bool,
    pub kind: CommitKind,
}

/// A commit's `type:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitKind {
    Normal,
    Highlight,
    Reverse,
    /// Mermaid's cherry marker: two cherries on stems.
    CherryPick,
}

/// `gitGraph`: a lane per branch, commits left to right in the order given;
/// `branch` (with `order:`), `checkout`/`switch`, `merge` and `cherry-pick`
/// (as a commit), `id:`, `tag:` and `type:` on commits. Lanes go top to
/// bottom by order, a branch without one by when it was made.
fn git(lines: &[&str], measure: Measure) -> Git {
    const STEP: f32 = 56.0;
    const LANE: f32 = 44.0;
    let mut lanes: Vec<(String, f32)> = vec![("main".into(), 0.0)];
    // The last commit on each lane, if any.
    let mut tips: Vec<Option<usize>> = vec![None];
    // Where a branch starts: the commit it was made from.
    let mut roots: Vec<Option<usize>> = vec![None];
    let mut current = 0usize;
    // Each lane's place: its `order:`, or the order it was made in.
    let mut orders: Vec<f32> = vec![0.0];
    let mut commits: Vec<Commit> = Vec::new();
    let mut lines_out = Vec::new();
    let attribute = |line: &str, key: &str| -> String {
        line.split_once(key).map_or(String::new(), |(_, rest)| {
            let rest = rest.trim_start();
            match rest.strip_prefix('"') {
                Some(quoted) => quoted.split('"').next().unwrap_or("").to_string(),
                None => rest.split_whitespace().next().unwrap_or("").to_string(),
            }
        })
    };
    let branch_name = |rest: &str| -> String {
        match rest.strip_prefix('"') {
            Some(q) => q.split('"').next().unwrap_or("").to_string(),
            None => rest.split_whitespace().next().unwrap_or("").to_string(),
        }
    };
    let lane_of = |lanes: &Vec<(String, f32)>, name: &str| lanes.iter().position(|l| l.0 == name);
    for line in lines {
        let word = line.split_whitespace().next().unwrap_or("");
        let rest = line[word.len()..].trim();
        match word {
            "commit" | "cherry-pick" | "merge" => {
                let mut merged = None;
                if word == "merge" {
                    let name = branch_name(rest);
                    merged = lane_of(&lanes, &name).and_then(|l| tips[l]);
                }
                let x = 24.0 + commits.len() as f32 * STEP;
                let at = (x, lanes[current].1);
                let index = commits.len();
                if let Some(previous) = tips[current].or(roots[current]) {
                    lines_out.push((commits[previous].at, at, current));
                }
                if let Some(from) = merged {
                    let lane = commits[from].lane;
                    lines_out.push((commits[from].at, at, lane));
                }
                // A cherry-pick's `id:` names the commit it copies.
                let (label, tag) = match (word, attribute(line, "id:"), attribute(line, "tag:")) {
                    ("cherry-pick", id, tag) => (format!("{index}"), if tag.is_empty() { format!("cherry-pick:{id}") } else { tag }),
                    (_, id, tag) if !id.is_empty() => (id, tag),
                    ("merge", _, tag) => (String::new(), tag),
                    (_, _, tag) => (format!("{index}"), tag),
                };
                // Mermaid ignores a cherry-pick's `type:`.
                let kind = match (word, attribute(line, "type:").as_str()) {
                    ("cherry-pick", _) => CommitKind::CherryPick,
                    (_, "HIGHLIGHT") => CommitKind::Highlight,
                    (_, "REVERSE") => CommitKind::Reverse,
                    _ => CommitKind::Normal,
                };
                commits.push(Commit { at, label, tag, lane: current, merge: merged.is_some(), kind });
                tips[current] = Some(index);
            }
            "branch" => {
                let name = branch_name(rest);
                current = match lane_of(&lanes, &name) {
                    Some(at) => at,
                    None => {
                        orders.push(attribute(line, "order:").parse().unwrap_or(lanes.len() as f32));
                        lanes.push((name, lanes.len() as f32 * LANE));
                        tips.push(None);
                        roots.push(tips[current].or(roots[current]));
                        lanes.len() - 1
                    }
                };
            }
            "checkout" | "switch" => {
                let name = branch_name(rest);
                if let Some(at) = lane_of(&lanes, &name) {
                    current = at;
                }
            }
            _ => {}
        }
    }
    // Lanes were laid at their index; move each to its rank by order.
    let mut ranked: Vec<usize> = (0..lanes.len()).collect();
    ranked.sort_by(|&a, &b| orders[a].total_cmp(&orders[b]).then(a.cmp(&b)));
    let mut rank = vec![0usize; lanes.len()];
    for (r, &lane) in ranked.iter().enumerate() {
        rank[lane] = r;
    }
    let moved = |y: f32| rank[(y / LANE).round() as usize] as f32 * LANE;
    for (_, y) in &mut lanes {
        *y = moved(*y);
    }
    for c in &mut commits {
        c.at.1 = moved(c.at.1);
    }
    for (a, b, _) in &mut lines_out {
        a.1 = moved(a.1);
        b.1 = moved(b.1);
    }
    let label_w = lanes.iter().map(|l| measure(&l.0).0).fold(40.0_f32, f32::max) + 16.0;
    let top = commits
        .iter()
        .filter(|c| c.at.1 == 0.0 && !c.tag.is_empty())
        .map(|c| 24.0 + measure(&c.tag).1 / 2.0)
        .fold(20.0_f32, f32::max);
    for (_, y) in &mut lanes {
        *y += top;
    }
    for c in &mut commits {
        c.at = (c.at.0 + label_w, c.at.1 + top);
    }
    for (a, b, _) in &mut lines_out {
        *a = (a.0 + label_w, a.1 + top);
        *b = (b.0 + label_w, b.1 + top);
    }
    let width = commits
        .iter()
        .map(|c| c.at.0 + measure(&c.label).0.max(measure(&c.tag).0) / 2.0 + 12.0)
        .fold(label_w + 48.0 + commits.len() as f32 * STEP, f32::max);
    let height = commits
        .iter()
        .map(|c| c.at.1 + 11.0 + measure(&c.label).1 + 8.0)
        .fold(top + lanes.len() as f32 * LANE + 16.0, f32::max);
    Git { title: String::new(), lanes, commits, lines: lines_out, size: (width, height) }
}

#[derive(Debug)]
pub struct Timeline {
    pub title: String,
    pub size: (f32, f32),
    /// Section name, x0, x1, y0, y1.
    pub sections: Vec<(String, f32, f32, f32, f32)>,
    pub periods: Vec<Period>,
    pub axis_y: f32,
}

#[derive(Debug)]
pub struct Period {
    pub label: String,
    pub rect: (f32, f32, f32, f32),
    pub section: usize,
    pub events: Vec<(String, (f32, f32, f32, f32))>,
}

/// `timeline`: periods left to right under optional `section` bands, each with
/// stacked event cards below an axis line.
fn timeline(lines: &[&str], measure: Measure) -> Timeline {
    let mut title = String::new();
    let mut sections: Vec<String> = Vec::new();
    let mut raw: Vec<(String, usize, Vec<String>)> = Vec::new();
    for &line in lines {
        let word = line.split_whitespace().next().unwrap_or("");
        if word == "title" {
            title = label(line[word.len()..].trim());
            continue;
        }
        if word == "section" {
            sections.push(label(line[word.len()..].trim()));
            continue;
        }
        if let Some(rest) = line.strip_prefix(':') {
            if let Some(last) = raw.last_mut() {
                for ev in rest.split(':').map(label).filter(|s| !s.is_empty()) {
                    last.2.push(ev);
                }
            }
            continue;
        }
        if sections.is_empty() {
            sections.push(String::new());
        }
        let sec = sections.len() - 1;
        let mut parts = line.split(':');
        let period = label(parts.next().unwrap_or(""));
        if period.is_empty() {
            continue;
        }
        let events: Vec<String> = parts.map(label).filter(|s| !s.is_empty()).collect();
        raw.push((period, sec, events));
    }
    let has_sections = sections.iter().any(|s| !s.is_empty());
    let mut y = if title.is_empty() { 12.0 } else { measure(&title).1 + 20.0 };
    let sec_y0 = y;
    let sec_y1 = sec_y0 + 24.0;
    if has_sections {
        y = sec_y1 + 12.0;
    }
    let period_h = raw.iter().map(|(p, _, _)| measure(p).1 + 16.0).fold(30.0_f32, f32::max);
    let period_y0 = y;
    let period_y1 = period_y0 + period_h;
    let axis_y = period_y1 + 14.0;
    let events_y0 = axis_y + 14.0;
    let gap = 14.0;
    let mut x = 16.0;
    let mut periods = Vec::with_capacity(raw.len());
    let mut sec_bounds: Vec<(f32, f32)> = vec![(f32::INFINITY, f32::NEG_INFINITY); sections.len()];
    let mut max_y = axis_y + 16.0;
    for (p_label, sec, evs) in raw {
        let col_w = evs
            .iter()
            .map(|e| measure(e).0)
            .chain(std::iter::once(measure(&p_label).0))
            .fold(96.0_f32, f32::max)
            + 24.0;
        let prect = (x, period_y0, x + col_w, period_y1);
        sec_bounds[sec].0 = sec_bounds[sec].0.min(x);
        sec_bounds[sec].1 = sec_bounds[sec].1.max(x + col_w);
        let mut ey = events_y0;
        let mut events = Vec::with_capacity(evs.len());
        for ev in evs {
            let eh = measure(&ev).1 + 14.0;
            events.push((ev, (x, ey, x + col_w, ey + eh)));
            ey += eh + 10.0;
            max_y = max_y.max(ey);
        }
        periods.push(Period { label: p_label, rect: prect, section: sec, events });
        x += col_w + gap;
    }
    let section_bands: Vec<(String, f32, f32, f32, f32)> = if has_sections {
        sections
            .into_iter()
            .zip(sec_bounds)
            .filter(|(_, (x0, x1))| x0.is_finite() && x1.is_finite())
            .map(|(name, (x0, x1))| (name, x0, x1, sec_y0, sec_y1))
            .collect()
    } else {
        Vec::new()
    };
    let width = (x + 16.0).max(if title.is_empty() { 120.0 } else { measure(&title).0 + 32.0 });
    Timeline { title, size: (width, max_y + 8.0), sections: section_bands, periods, axis_y }
}

#[derive(Debug)]
pub struct Quadrant {
    pub title: String,
    pub size: (f32, f32),
    /// Plot rectangle `(x0, y0, x1, y1)`.
    pub plot: (f32, f32, f32, f32),
    pub x_axis: (String, String),
    pub y_axis: (String, String),
    /// Labels for `[quadrant-1 (TR), quadrant-2 (TL), quadrant-3 (BL), quadrant-4 (BR)]`.
    pub quadrants: [String; 4],
    pub points: Vec<QuadrantPoint>,
}

#[derive(Debug)]
pub struct QuadrantPoint {
    pub label: String,
    pub at: (f32, f32),
    pub radius: f32,
    pub color: Option<[u8; 3]>,
}

/// `quadrantChart`: 2×2 plot of `[x, y]` points in `0..=1`, with axis and
/// quadrant labels.
fn quadrant(lines: &[&str], measure: Measure) -> Quadrant {
    let mut title = String::new();
    let mut x_axis = (String::new(), String::new());
    let mut y_axis = (String::new(), String::new());
    let mut quadrants: [String; 4] = Default::default();
    let mut raw_points: Vec<(String, f32, f32, f32, Option<[u8; 3]>)> = Vec::new();
    let split_axis = |rest: &str| -> (String, String) {
        match rest.split_once("-->") {
            Some((a, b)) => (label(a), label(b)),
            None => (label(rest), String::new()),
        }
    };
    for &line in lines {
        let word = line.split_whitespace().next().unwrap_or("");
        match word {
            "title" => title = label(line[word.len()..].trim()),
            "x-axis" => x_axis = split_axis(line[word.len()..].trim()),
            "y-axis" => y_axis = split_axis(line[word.len()..].trim()),
            "quadrant-1" => quadrants[0] = label(line[word.len()..].trim()),
            "quadrant-2" => quadrants[1] = label(line[word.len()..].trim()),
            "quadrant-3" => quadrants[2] = label(line[word.len()..].trim()),
            "quadrant-4" => quadrants[3] = label(line[word.len()..].trim()),
            "classDef" => {}
            _ => {
                if let Some((name, rest)) = line.split_once(':')
                    && let Some(open) = rest.find('[')
                    && let Some(close_rel) = rest[open + 1..].find(']')
                {
                    let coords = &rest[open + 1..open + 1 + close_rel];
                    let mut nums = coords.split(',').filter_map(|s| s.trim().parse::<f32>().ok());
                    if let (Some(x), Some(y)) = (nums.next(), nums.next()) {
                        let mut radius = 6.0_f32;
                        let mut color = None;
                        let after = &rest[open + 1 + close_rel + 1..];
                        for decl in after.split([',', ';']) {
                            if let Some((k, v)) = decl.split_once(':') {
                                match k.trim() {
                                    "radius" => radius = v.trim().parse::<f32>().unwrap_or(radius).clamp(2.0, 20.0),
                                    "color" => color = css_color(v.trim()),
                                    _ => {}
                                }
                            }
                        }
                        let name = name.split(":::").next().unwrap_or(name);
                        raw_points.push((label(name), x.clamp(0.0, 1.0), y.clamp(0.0, 1.0), radius, color));
                    }
                }
            }
        }
    }
    let y_label_w = measure(&y_axis.0).0.max(measure(&y_axis.1).0);
    let left = if y_label_w > 0.0 { y_label_w + 22.0 } else { 20.0 };
    let top = if title.is_empty() { 16.0 } else { measure(&title).1 + 22.0 };
    let plot_w = 420.0_f32;
    let plot_h = 320.0_f32;
    let plot = (left, top, left + plot_w, top + plot_h);
    let points: Vec<QuadrantPoint> = raw_points
        .into_iter()
        .map(|(name, x, y, radius, color)| QuadrantPoint {
            label: name,
            at: (plot.0 + x * plot_w, plot.3 - y * plot_h),
            radius,
            color,
        })
        .collect();
    let bottom = plot.3 + if x_axis.0.is_empty() && x_axis.1.is_empty() { 16.0 } else { 32.0 };
    let right = (plot.2 + 20.0)
        .max(if title.is_empty() { 0.0 } else { measure(&title).0 + 32.0 })
        .max(points.iter().map(|p| p.at.0 + measure(&p.label).0 / 2.0 + 12.0).fold(0.0_f32, f32::max));
    Quadrant { title, size: (right, bottom), plot, x_axis, y_axis, quadrants, points }
}

#[derive(Debug)]
pub struct XyChart {
    pub title: String,
    pub size: (f32, f32),
    pub plot: (f32, f32, f32, f32),
    pub x_title: String,
    pub y_title: String,
    pub x_labels: Vec<(f32, String)>,
    pub y_ticks: Vec<(f32, String)>,
    /// Bars as `(rect, series_index)`.
    pub bars: Vec<((f32, f32, f32, f32), usize)>,
    /// Line series as `(points, series_index)`.
    pub lines: Vec<(Vec<(f32, f32)>, usize)>,
}

/// `xychart-beta` / `xychart`: categorical/numeric x-axis with grouped `bar`
/// and `line` series.
fn xychart(lines: &[&str], measure: Measure) -> XyChart {
    let mut title = String::new();
    let mut x_title = String::new();
    let mut y_title = String::new();
    let mut x_cats: Vec<String> = Vec::new();
    let mut y_range: Option<(f64, f64)> = None;
    let mut bar_series: Vec<Vec<f64>> = Vec::new();
    let mut line_series: Vec<Vec<f64>> = Vec::new();
    let parse_nums = |s: &str| -> Vec<f64> {
        let Some(open) = s.find('[') else { return Vec::new() };
        let Some(close) = s[open + 1..].find(']') else { return Vec::new() };
        s[open + 1..open + 1 + close].split(',').filter_map(|p| p.trim().parse::<f64>().ok()).collect()
    };
    fn strip_quoted_prefix(s: &str) -> (String, &str) {
        let s = s.trim();
        if let Some(inner) = s.strip_prefix('"')
            && let Some(end) = inner.find('"')
        {
            return (label(&inner[..end]), inner[end + 1..].trim());
        }
        (String::new(), s)
    }
    for &line in lines {
        let word = line.split_whitespace().next().unwrap_or("");
        let rest = line[word.len()..].trim();
        match word {
            "title" => title = label(rest),
            "x-axis" => {
                let (xt, after) = strip_quoted_prefix(rest);
                if !xt.is_empty() {
                    x_title = xt;
                }
                if let Some(open) = after.find('[')
                    && let Some(close) = after[open + 1..].find(']')
                {
                    x_cats = after[open + 1..open + 1 + close].split(',').map(label).filter(|s| !s.is_empty()).collect();
                } else if let Some((a, b)) = after.split_once("-->")
                    && let (Ok(lo), Ok(hi)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>())
                {
                    x_cats = (0..=4).map(|i| format_num(lo + (hi - lo) * i as f64 / 4.0)).collect();
                } else if x_title.is_empty() && !after.is_empty() {
                    x_title = label(after);
                }
            }
            "y-axis" => {
                let (yt, after) = strip_quoted_prefix(rest);
                if !yt.is_empty() {
                    y_title = yt;
                }
                if let Some((a, b)) = after.split_once("-->")
                    && let (Ok(lo), Ok(hi)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>())
                {
                    y_range = Some((lo.min(hi), lo.max(hi)));
                } else if y_title.is_empty() && !after.is_empty() {
                    y_title = label(after);
                }
            }
            "bar" => {
                let vals = parse_nums(rest);
                if !vals.is_empty() {
                    bar_series.push(vals);
                }
            }
            "line" => {
                let vals = parse_nums(rest);
                if !vals.is_empty() {
                    line_series.push(vals);
                }
            }
            _ => {}
        }
    }
    let count = x_cats
        .len()
        .max(bar_series.iter().map(Vec::len).max().unwrap_or(0))
        .max(line_series.iter().map(Vec::len).max().unwrap_or(0))
        .max(1);
    if x_cats.len() < count {
        for i in x_cats.len()..count {
            x_cats.push((i + 1).to_string());
        }
    }
    let all_vals = bar_series.iter().chain(&line_series).flat_map(|s| s.iter().copied());
    let (y_min, mut y_max) = match y_range {
        Some(r) => r,
        None => {
            let lo = all_vals.clone().fold(f64::INFINITY, f64::min);
            let hi = all_vals.fold(f64::NEG_INFINITY, f64::max);
            if lo.is_finite() && hi.is_finite() {
                (if !bar_series.is_empty() { lo.min(0.0) } else { lo }, hi)
            } else {
                (0.0, 100.0)
            }
        }
    };
    if (y_max - y_min).abs() < 1e-9 {
        y_max = y_min + 1.0;
    }
    let tick_count = 5usize;
    let tick_labels: Vec<String> = (0..tick_count).map(|i| format_num(y_min + (y_max - y_min) * i as f64 / (tick_count - 1) as f64)).collect();
    let tick_w = tick_labels.iter().map(|t| measure(t).0).fold(24.0_f32, f32::max);
    let left = tick_w + 20.0 + if y_title.is_empty() { 0.0 } else { 18.0 };
    let top = if title.is_empty() { 16.0 } else { measure(&title).1 + 22.0 } + if y_title.is_empty() { 0.0 } else { 16.0 };
    let cat_w = x_cats.iter().map(|c| measure(c).0 + 16.0).fold(52.0_f32, f32::max);
    let plot_w = (count as f32 * cat_w).max(360.0);
    let plot_h = 240.0_f32;
    let plot = (left, top, left + plot_w, top + plot_h);
    let y_of = |v: f64| -> f32 {
        let t = ((v - y_min) / (y_max - y_min)).clamp(0.0, 1.0) as f32;
        plot.3 - t * plot_h
    };
    let y_ticks: Vec<(f32, String)> = tick_labels
        .into_iter()
        .enumerate()
        .map(|(i, t)| (plot.3 - plot_h * i as f32 / (tick_count - 1) as f32, t))
        .collect();
    let slot_w = plot_w / count as f32;
    let x_labels: Vec<(f32, String)> = x_cats.into_iter().enumerate().map(|(i, c)| (plot.0 + (i as f32 + 0.5) * slot_w, c)).collect();
    let baseline = y_of(0.0_f64.clamp(y_min, y_max));
    let mut bars = Vec::new();
    let n_bars = bar_series.len();
    if n_bars > 0 {
        let group_w = (slot_w * 0.68).max(8.0);
        let bw = group_w / n_bars as f32;
        for (si, series) in bar_series.iter().enumerate() {
            for (ci, &val) in series.iter().enumerate() {
                let x0 = plot.0 + (ci as f32 + 0.5) * slot_w - group_w / 2.0 + si as f32 * bw + 1.0;
                let x1 = (x0 + bw - 2.0).max(x0 + 2.0);
                let yv = y_of(val);
                bars.push(((x0, yv.min(baseline), x1, yv.max(baseline)), si));
            }
        }
    }
    let mut chart_lines = Vec::new();
    for (si, series) in line_series.iter().enumerate() {
        let pts: Vec<(f32, f32)> = series.iter().enumerate().map(|(ci, &val)| (plot.0 + (ci as f32 + 0.5) * slot_w, y_of(val))).collect();
        if !pts.is_empty() {
            chart_lines.push((pts, n_bars + si));
        }
    }
    let bottom = plot.3 + 28.0 + if x_title.is_empty() { 0.0 } else { 20.0 };
    let right = (plot.2 + 20.0).max(if title.is_empty() { 0.0 } else { measure(&title).0 + 32.0 });
    XyChart { title, size: (right, bottom), plot, x_title, y_title, x_labels, y_ticks, bars, lines: chart_lines }
}

fn format_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[derive(Debug)]
pub struct Kanban {
    pub title: String,
    pub size: (f32, f32),
    pub columns: Vec<KanbanColumn>,
}

#[derive(Debug)]
pub struct KanbanColumn {
    pub title: String,
    pub rect: (f32, f32, f32, f32),
    pub cards: Vec<KanbanCard>,
}

#[derive(Debug)]
pub struct KanbanCard {
    pub label: String,
    pub meta: String,
    /// 0 low, 1 normal, 2 high, 3 very high.
    pub priority: Option<u8>,
    pub rect: (f32, f32, f32, f32),
}

/// `kanban`: columns by top indentation level, stacked task cards beneath with
/// optional `@{ assigned, ticket, priority }` metadata.
fn kanban(source: &str, measure: Measure) -> Kanban {
    let parse_item = |text: &str| -> (String, String, Option<u8>) {
        let (main, meta_str) = match text.split_once("@{") {
            Some((a, b)) => (a.trim(), b.trim_end_matches('}').trim()),
            None => (text.trim(), ""),
        };
        let title = if let Some(open) = main.find('[')
            && main.ends_with(']')
        {
            label(&main[open + 1..main.len() - 1])
        } else {
            label(main)
        };
        let mut parts = Vec::new();
        let mut priority = None;
        for entry in meta_str.split(',') {
            let Some((k, v)) = entry.split_once(':') else { continue };
            let v = v.trim().trim_matches(['\'', '"']).trim();
            if v.is_empty() {
                continue;
            }
            match k.trim().to_ascii_lowercase().as_str() {
                "ticket" | "assigned" => parts.push(v.to_string()),
                "priority" => {
                    priority = match v.to_ascii_lowercase().as_str() {
                        "very high" => Some(3),
                        "high" => Some(2),
                        "low" | "very low" => Some(0),
                        _ => Some(1),
                    };
                }
                _ => {}
            }
        }
        (title, parts.join(" · "), priority)
    };
    let mut raw_cols: Vec<(String, Vec<(String, String, Option<u8>)>)> = Vec::new();
    let mut col_indent: Option<usize> = None;
    for raw in source.lines().skip(1) {
        let raw = strip_comment(raw);
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        let base = *col_indent.get_or_insert(indent);
        if indent <= base {
            col_indent = Some(indent);
            let (col_title, _, _) = parse_item(text);
            raw_cols.push((col_title, Vec::new()));
        } else {
            if raw_cols.is_empty() {
                raw_cols.push((String::new(), Vec::new()));
            }
            raw_cols.last_mut().unwrap().1.push(parse_item(text));
        }
    }
    let top = 12.0;
    let header_h = 28.0;
    let pad = 10.0;
    let gap = 14.0;
    let mut x = 12.0;
    let mut columns = Vec::with_capacity(raw_cols.len());
    let mut max_h = 80.0_f32;
    for (ctitle, raw_cards) in raw_cols {
        let col_w = raw_cards
            .iter()
            .map(|(l, m, _)| measure(l).0.max(measure(m).0))
            .chain(std::iter::once(measure(&ctitle).0))
            .fold(130.0_f32, f32::max)
            + 28.0;
        let mut cy = top + header_h + pad;
        let mut cards = Vec::with_capacity(raw_cards.len());
        for (clabel, meta, priority) in raw_cards {
            let lh = measure(&clabel).1;
            let mh = if meta.is_empty() { 0.0 } else { measure(&meta).1 + 4.0 };
            let ch = lh + mh + 14.0;
            cards.push(KanbanCard {
                label: clabel,
                meta,
                priority,
                rect: (x + pad, cy, x + col_w - pad, cy + ch),
            });
            cy += ch + 8.0;
        }
        let col_bottom = (cy + 4.0).max(top + header_h + 24.0);
        max_h = max_h.max(col_bottom);
        columns.push(KanbanColumn { title: ctitle, rect: (x, top, x + col_w, col_bottom), cards });
        x += col_w + gap;
    }
    for col in &mut columns {
        col.rect.3 = max_h;
    }
    Kanban { title: String::new(), size: ((x - gap + 12.0).max(120.0), max_h + 12.0), columns }
}

fn pie(lines: &[&str]) -> Pie {
    let mut title = lines[0].trim_start_matches("pie").trim().trim_start_matches("showData").trim().trim_start_matches("title").trim().to_string();
    let mut slices = Vec::new();
    for line in &lines[1..] {
        if let Some(rest) = line.strip_prefix("title") {
            title = rest.trim().to_string();
        } else if let Some((name, value)) = line.rsplit_once(':')
            && let Ok(value) = value.trim().parse::<f64>()
            && value > 0.0
        {
            slices.push((label(name), value));
        }
    }
    Pie { title, slices }
}

/// `text` cut into Markdown (`false`) and the bodies of ```mermaid blocks
/// (`true`); an unclosed block (still streaming) stays Markdown.
pub fn split(text: &str) -> Vec<(bool, &str)> {
    let mut parts = Vec::new();
    let mut from = 0;
    let mut at = 0;
    while at < text.len() {
        let line_end = text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
        let line = text[at..line_end].trim();
        let fence_char = line.chars().next().filter(|&c| c == '`' || c == '~');
        let fence_len = fence_char.map_or(0, |fc| line.chars().take_while(|&c| c == fc).count());
        let lang = line[fence_len..].split_whitespace().next().unwrap_or("");
        if fence_len >= 3 && lang.eq_ignore_ascii_case("mermaid") {
            let fc = fence_char.unwrap();
            let body = line_end;
            let mut close = body;
            let mut found = None;
            while close < text.len() {
                let end = text[close..].find('\n').map_or(text.len(), |i| close + i + 1);
                let candidate = text[close..end].trim();
                if candidate.len() >= fence_len && candidate.chars().all(|c| c == fc) {
                    found = Some((close, end));
                    break;
                }
                close = end;
            }
            if let Some((close, end)) = found {
                if at > from {
                    parts.push((false, &text[from..at]));
                }
                parts.push((true, &text[body..close]));
                from = end;
                at = end;
                continue;
            }
        }
        at = line_end;
    }
    if from < text.len() {
        parts.push((false, &text[from..]));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight units a character, sixteen a line.
    fn measure(text: &str) -> (f32, f32) {
        let lines: Vec<&str> = text.split('\n').collect();
        (lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 8.0, lines.len() as f32 * 16.0)
    }

    fn gantt_of(source: &str) -> Gantt {
        match parse(source, &measure) {
            Diagram::Gantt(g) => g,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn xychart_and_kanban_lay_out_series_and_columns() {
        let Diagram::XyChart(xy) = parse(
            "xychart-beta
            title \"Sales Revenue\"
            x-axis [jan, feb, mar]
            y-axis \"USD\" 0 --> 100
            bar [40, 60, 80]
            line [30, 55, 90]",
            &measure,
        ) else {
            panic!()
        };
        assert_eq!(xy.title, "Sales Revenue");
        assert_eq!(xy.x_labels.len(), 3);
        assert_eq!(xy.bars.len(), 3);
        assert_eq!(xy.lines.len(), 1);
        assert_eq!(xy.lines[0].0.len(), 3);
        // Higher value (80) has smaller y (higher on screen) than lower value (40).
        assert!(xy.bars[2].0.1 < xy.bars[0].0.1);

        let Diagram::Kanban(kb) = parse(
            "kanban
            Todo
                t1[Write docs]@{ assigned: 'Alice', priority: 'High' }
            Done
                t2[Ship 0.1.5]@{ ticket: PR-42 }",
            &measure,
        ) else {
            panic!()
        };
        assert_eq!(kb.columns.len(), 2);
        assert_eq!(kb.columns[0].title, "Todo");
        assert_eq!(kb.columns[0].cards[0].label, "Write docs");
        assert_eq!(kb.columns[0].cards[0].meta, "Alice");
        assert_eq!(kb.columns[0].cards[0].priority, Some(2));
        assert_eq!(kb.columns[1].cards[0].meta, "PR-42");
        assert!(kb.columns[0].rect.2 < kb.columns[1].rect.0);
    }

    #[test]
    fn a_quadrant_chart_maps_points_and_labels() {
        let Diagram::Quadrant(q) = parse(
            "quadrantChart
            title Reach vs Engagement
            x-axis Low Reach --> High Reach
            y-axis Low Engagement --> High Engagement
            quadrant-1 Expand
            quadrant-2 Promote
            quadrant-3 Re-evaluate
            quadrant-4 Improve
            Campaign A: [0.2, 0.8]
            Campaign B: [0.8, 0.2] radius: 9, color: #ff0000",
            &measure,
        ) else {
            panic!()
        };
        assert_eq!(q.title, "Reach vs Engagement");
        assert_eq!(q.x_axis, ("Low Reach".to_string(), "High Reach".to_string()));
        assert_eq!(q.y_axis, ("Low Engagement".to_string(), "High Engagement".to_string()));
        assert_eq!(q.quadrants[0], "Expand");
        assert_eq!(q.points.len(), 2);
        // A (0.2, 0.8) is top-left of B (0.8, 0.2).
        assert!(q.points[0].at.0 < q.points[1].at.0 && q.points[0].at.1 < q.points[1].at.1);
        assert_eq!((q.points[1].radius, q.points[1].color), (9.0, Some([255, 0, 0])));
    }

    #[test]
    fn a_timeline_lays_out_sections_periods_and_continuation_events() {
        let Diagram::Timeline(tl) = parse(
            "timeline
            title History
            section Early
                2002 : LinkedIn
                2004 : Facebook
                     : Google
            section Mobile
                2006 : Twitter : First tweet",
            &measure,
        ) else {
            panic!()
        };
        assert_eq!(tl.title, "History");
        assert_eq!(tl.sections.len(), 2);
        assert_eq!(tl.periods.len(), 3);
        assert_eq!(tl.periods[1].events.len(), 2);
        assert_eq!(tl.periods[2].events.len(), 2);
        assert!(tl.periods[0].rect.2 < tl.periods[1].rect.0 && tl.periods[1].rect.2 < tl.periods[2].rect.0);
        assert!(tl.periods[1].events[0].1.3 < tl.periods[1].events[1].1.1);
    }

    #[test]
    fn a_journey_puts_tasks_under_their_sections_at_their_scores() {
        let j = match parse("journey\n  title My day\n  section Morning\n    Make tea: 5: Me\n    Commute: 2: Me, Cat\n  section Evening\n    Read: 4: Me\n", &measure) {
            Diagram::Journey(j) => j,
            other => panic!("{other:?}"),
        };
        assert_eq!(j.title, "My day");
        assert_eq!(j.tasks.iter().map(|t| (t.label.as_str(), t.score, t.section)).collect::<Vec<_>>(), [("Make tea", 5, 0), ("Commute", 2, 0), ("Read", 4, 1)]);
        assert_eq!(j.tasks[1].actors, "Me, Cat");
        assert!(j.tasks[0].x < j.tasks[1].x && j.tasks[1].x < j.tasks[2].x);
        // Section bands cover their tasks.
        assert!(j.sections[0].1 < j.tasks[0].x && j.tasks[1].x < j.sections[0].2 && j.sections[0].2 <= j.sections[1].1);
    }

    #[test]
    fn git_graph_handles_quoted_branches_and_top_lane_tags() {
        let Diagram::Git(g) = parse(
            "gitGraph\n  commit tag: \"v1.0.0\"\n  branch \"feature/auth\" order: 2\n  checkout \"feature/auth\"\n  commit id: \"Add login\"\n  checkout main\n  merge \"feature/auth\" tag: \"v1.1.0\"",
            &measure,
        ) else {
            panic!()
        };
        assert_eq!(g.lanes.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["main", "feature/auth"]);
        assert!(g.commits[2].merge);
        // Tag badge on lane 0 stays strictly inside y >= 0.
        let tag_top = g.commits[0].at.1 - 16.0 - measure("v1.0.0").1 / 2.0 - 2.0;
        assert!(tag_top >= 0.0, "tag clipped at {tag_top}");
        let last = g.commits.last().unwrap();
        assert!(last.at.0 + measure(&last.tag).0 / 2.0 <= g.size.0);
    }

    #[test]
    fn a_git_graph_has_a_lane_per_branch_and_lines_for_merges() {
        let g = match parse("gitGraph\n  commit\n  commit id: \"A\"\n  branch develop\n  checkout develop\n  commit\n  checkout main\n  commit tag: \"v1\"\n  merge develop\n", &measure) {
            Diagram::Git(g) => g,
            other => panic!("{other:?}"),
        };
        assert_eq!(g.lanes.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["main", "develop"]);
        assert_eq!(g.commits.len(), 5);
        assert_eq!(g.commits[1].label, "A");
        assert_eq!(g.commits[3].tag, "v1");
        assert_eq!(g.commits.iter().map(|c| c.lane).collect::<Vec<_>>(), [0, 0, 1, 0, 0]);
        assert!(g.commits[4].merge);
        // develop's first commit starts from A; the merge draws from develop's tip.
        assert!(g.lines.contains(&(g.commits[1].at, g.commits[2].at, 1)));
        assert!(g.lines.contains(&(g.commits[2].at, g.commits[4].at, 1)));
        assert!(g.commits.windows(2).all(|w| w[0].at.0 < w[1].at.0));
    }

    #[test]
    fn tick_intervals_follow_d3_fields_and_today_is_marked() {
        let day = |y, m, d| days_from_civil(y, m, d) as f64;
        let lines = |extra: &str| -> Vec<String> {
            let text = format!("dateFormat YYYY-MM-DD\n{extra}\nA : 2026-10-01, 2026-11-20\n");
            text.lines().map(str::to_string).collect()
        };
        let chart = |extra: &str, today: f64| {
            let owned = lines(extra);
            gantt(&owned.iter().map(String::as_str).collect::<Vec<_>>(), &measure, today)
        };
        let texts = |g: &Gantt| g.ticks.iter().map(|t| t.1.clone()).collect::<Vec<_>>();
        // Days of the month 1, 11, 21, 31; then Sundays of even weeks since 1970.
        let ten = chart("tickInterval 10day", 0.0);
        assert_eq!(texts(&ten), ["10-01", "10-11", "10-21", "10-31", "11-01", "11-11"]);
        let weeks = chart("tickInterval 2week\naxisFormat %a %d", 0.0);
        assert_eq!(texts(&weeks), ["Sun 04", "Sun 18", "Sun 01", "Sun 15"]);
        assert_eq!(texts(&chart("tickInterval 1month", 0.0)), ["2026-10", "2026-11"]);
        // Too many ticks or a unit Mermaid lacks: the automatic ones.
        let automatic = texts(&chart("", 0.0));
        assert_eq!(texts(&chart("tickInterval 1minute", 0.0)), automatic);
        assert_eq!(texts(&chart("tickInterval 1fortnight", 0.0)), automatic);
        assert_eq!(interval_ticks(0.0, 0.25, 3, "hour").map(|t| t.len()), Some(3));
        // Today, inside the axis: red and 2 px unless styled; outside or off: none.
        let marked = chart("", day(2026, 10, 14));
        let x = marked.ticks[0].0 + (marked.ticks[1].0 - marked.ticks[0].0) * (day(2026, 10, 14) - day(2026, 10, 1)) as f32 / 7.0;
        let today = marked.today.unwrap();
        assert!((today.x - x).abs() < 1e-3, "{} against {x}", today.x);
        assert_eq!((today.rgb, today.width, today.opacity), ([255, 0, 0], 2.0, 1.0));
        let styled = chart("todayMarker stroke-width:5px,stroke:#0f0,opacity:0.5", day(2026, 10, 14)).today.unwrap();
        assert_eq!((styled.rgb, styled.width, styled.opacity), ([0, 255, 0], 5.0, 0.5));
        assert!(chart("todayMarker off", day(2026, 10, 14)).today.is_none());
        assert!(chart("", day(2027, 1, 1)).today.is_none());
    }

    #[test]
    fn dates_are_days_since_1970() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28), 2);
        assert_eq!(civil_from_days(days_from_civil(2026, 10, 9)), (2026, 10, 9));
        assert_eq!(gantt_date("2026-10-09 12:00", "YYYY-MM-DD"), Some(days_from_civil(2026, 10, 9) as f64 + 0.5));
        assert_eq!(gantt_duration("2w"), Some(14.0));
        assert_eq!(gantt_date("tomorrow", "YYYY-MM-DD"), None);
        assert_eq!(gantt_date("9.10.2026", "D.M.YYYY"), Some(days_from_civil(2026, 10, 9) as f64));
        assert_eq!(gantt_date("10/09/26 06:30", "MM/DD/YY HH:mm"), Some(days_from_civil(2026, 10, 9) as f64 + 0.270_833_333_333_333_3));
        assert_eq!(gantt_date("86400", "X"), Some(1.0));
        // A date in another format still reads.
        assert_eq!(gantt_date("2026-10-09", "DD.MM.YYYY"), Some(days_from_civil(2026, 10, 9) as f64));
    }

    #[test]
    fn date_formats_take_names_quarters_ordinals_and_twelve_hours() {
        let day = |y, m, d| days_from_civil(y, m, d) as f64;
        assert_eq!(gantt_date("Oct 9, 2026", "MMM D, YYYY"), Some(day(2026, 10, 9)));
        assert_eq!(gantt_date("9 september 2026", "D MMMM YYYY"), Some(day(2026, 9, 9)));
        assert_eq!(gantt_date("Fri, 9th Oct 26", "ddd, Do MMM YY"), Some(day(2026, 10, 9)));
        assert_eq!(gantt_date("Q3 2026", "[Q]Q YYYY"), Some(day(2026, 7, 1)));
        assert_eq!(gantt_date("2026-10-09 6:30 PM", "YYYY-MM-DD h:mm A"), Some(day(2026, 10, 9) + 18.5 / 24.0));
        assert_eq!(gantt_date("2026-10-09 12:00 am", "YYYY-MM-DD hh:mm a"), Some(day(2026, 10, 9)));
        assert_eq!(gantt_date("2026-10-09T01:30:00+01:30", "YYYY-MM-DD[T]HH:mm:ssZ"), Some(day(2026, 10, 9)));
        assert_eq!(gantt_date("99-01-02", "YY-MM-DD"), Some(day(1999, 1, 2)));
        assert_eq!(gantt_date("Q5 2026", "[Q]Q YYYY"), None);
        assert_eq!(gantt_date("Okt 9, 2026", "MMM D, YYYY"), None);
        let noon = day(2026, 10, 9) + 0.5;
        assert_eq!(axis_date(noon, "%a %-d %b %Y, %I:%M %p (%j) %%"), "Fri 9 Oct 2026, 12:00 PM (282) %");
        assert_eq!(axis_date(day(2026, 1, 5), "%e/%m/%y %B %A"), " 5/01/26 January Monday");
        // In a chart: two quarters, the second twice as long.
        let g = gantt_of("gantt\n    dateFormat [Q]Q YYYY\n    A : Q1 2026, Q2 2026\n    B : Q2 2026, Q4 2026\n");
        let (a, b) = (g.bars[0].rect.2 - g.bars[0].rect.0, g.bars[1].rect.2 - g.bars[1].rect.0);
        assert!((b / a - 183.0 / 90.0).abs() < 1e-3, "{a} {b}");
    }

    #[test]
    fn gantt_tasks_follow_one_another_and_their_dependencies() {
        let g = gantt_of(
            "gantt\n    title Release\n    dateFormat YYYY-MM-DD\n    section Build\n    Design :done, a1, 2026-01-01, 10d\n    Code :active, a2, after a1, 2w\n    Ship :milestone, m1, after a2, 0d\n    section Test\n    Review :crit, 2026-01-05, until m1\n    Notes : 3d\n",
        );
        assert_eq!(g.title, "Release");
        assert_eq!(g.bars.len(), 5);
        let unit = (g.bars[0].rect.2 - g.bars[0].rect.0) / 10.0;
        // Code starts where Design ends and lasts 14 days.
        assert!((g.bars[1].rect.0 - g.bars[0].rect.2).abs() < 1e-3);
        assert!((g.bars[1].rect.2 - g.bars[1].rect.0 - 14.0 * unit).abs() < 1e-3);
        // Ship is a milestone at day 24; Review ends there; Notes follows Review.
        assert!(g.bars[2].milestone && g.bars[2].rect.0 == g.bars[2].rect.2);
        assert!((g.bars[3].rect.2 - g.bars[2].rect.0).abs() < 1e-3);
        assert!((g.bars[4].rect.0 - g.bars[3].rect.2).abs() < 1e-3);
        assert!(g.bars[0].done && g.bars[1].active && g.bars[3].crit);
        assert_eq!(g.sections.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["Build", "Test"]);
        // Rows below one another, a section heading row each.
        assert!(g.bars[3].rect.1 > g.bars[2].rect.3 + GANTT_ROW - 8.0);
        assert!(!g.ticks.is_empty() && g.ticks.len() <= 11);
    }

    #[test]
    fn gantt_durations_skip_excluded_days() {
        // 2026-01-02 is a Friday: three working days end on Wednesday.
        let g = gantt_of(
            "gantt\n    dateFormat DD.MM.YYYY\n    excludes weekends, 06.01.2026\n    A : a, 02.01.2026, 3d\n    B : after a, 1d\n    C : 05.01.2026, 08.01.2026\n",
        );
        assert_eq!(g.bars.len(), 3);
        let unit = (g.bars[2].rect.2 - g.bars[2].rect.0) / 3.0;
        let day = |x: f32| ((x - g.bars[0].rect.0) / unit).round() as i64;
        // Fri, Mon, Wed (Tuesday the 6th excluded): A ends on Thursday the 8th.
        assert_eq!(day(g.bars[0].rect.2), 6);
        assert_eq!((day(g.bars[1].rect.0), day(g.bars[1].rect.2)), (6, 7));
        // Saturday and Sunday shaded as one run, Tuesday as another.
        assert_eq!(g.excluded.iter().map(|&(a, b)| (day(a), day(b))).collect::<Vec<_>>(), [(1, 3), (4, 5)]);
    }

    #[test]
    fn git_lanes_follow_their_order_and_commits_keep_their_type() {
        let g = match parse(
            "gitGraph\n  commit\n  branch b order: 2\n  commit type: HIGHLIGHT\n  branch c order: 1\n  commit type: REVERSE\n  branch d\n  commit\n  cherry-pick id: \"1\"\n",
            &measure,
        ) {
            Diagram::Git(g) => g,
            other => panic!("{other:?}"),
        };
        let y = |name: &str| g.lanes.iter().find(|l| l.0 == name).unwrap().1;
        // main 0, c 1, b 2, d (made fourth) 3.
        assert!(y("main") < y("c") && y("c") < y("b") && y("b") < y("d"));
        assert_eq!(
            g.commits.iter().map(|c| c.kind).collect::<Vec<_>>(),
            [CommitKind::Normal, CommitKind::Highlight, CommitKind::Reverse, CommitKind::Normal, CommitKind::CherryPick]
        );
        assert_eq!((g.commits[4].label.as_str(), g.commits[4].tag.as_str()), ("4", "cherry-pick:1"));
        assert!(g.commits.iter().all(|c| c.at.1 == g.lanes[c.lane].1));
        assert!(g.lines.iter().all(|(a, b, _)| g.lanes.iter().any(|l| l.1 == a.1) && g.lanes.iter().any(|l| l.1 == b.1)));
    }

    fn flow_of(source: &str) -> Flow {
        match parse(source, &measure) {
            Diagram::Flow(flow) => flow,
            other => panic!("{other:?}"),
        }
    }

    fn node<'f>(flow: &'f Flow, id: &str) -> &'f Node {
        flow.nodes.iter().find(|n| n.id == id).unwrap()
    }

    #[test]
    fn multiple_edges_on_one_face_spread_their_ports_in_order() {
        let flow = flow_of("flowchart LR\nS[Source] --> A\nS --> B\nS --> C\nA --> T[Target]\nB --> T\nC --> T");
        let start_ys: Vec<f32> = flow.edges[0..3].iter().map(|e| e.points[0].1).collect();
        let end_ys: Vec<f32> = flow.edges[3..6].iter().map(|e| e.points.last().unwrap().1).collect();
        assert!(start_ys.windows(2).all(|w| w[0] + 2.0 < w[1]), "outgoing ports bunched: {start_ys:?}");
        assert!(end_ys.windows(2).all(|w| w[0] + 2.0 < w[1]), "incoming ports bunched: {end_ys:?}");
    }

    #[test]
    fn balanced_coordinates_center_trees_and_keep_long_edges_straight() {
        let flow = flow_of("flowchart TD\nR --> A\nR --> B\nR --> C");
        let (r, a, b, c) = (node(&flow, "R"), node(&flow, "A"), node(&flow, "B"), node(&flow, "C"));
        assert!((r.x - b.x).abs() < 1.0, "root {} should center over middle child {}", r.x, b.x);
        assert!(((b.x - a.x) - (c.x - b.x)).abs() < 1.0, "children should be symmetric");
        // Long edge A --> E spanning 3 intermediate ranks keeps its inner dummy segments collinear.
        let flow = flow_of("flowchart LR\nA --> B --> C --> D --> E\nA --> E");
        let long = &flow.edges[4].points;
        assert!(long.len() >= 6);
        let ys: Vec<f32> = long[1..long.len() - 1].iter().map(|p| p.1).collect();
        assert!(ys.windows(2).all(|w| (w[0] - w[1]).abs() < 1.0), "dummy chain bent: {ys:?}");
    }

    #[test]
    fn crossing_minimization_untangles_crossed_bipartite_edges() {
        // Declared crossed (A1->B2, A2->B1): crossing minimization reorders to 0 crossings.
        let flow = flow_of("flowchart LR\nA1 --> B2\nA2 --> B1\nA1 --> B1");
        let (a1, a2, b1, b2) = (node(&flow, "A1").y, node(&flow, "A2").y, node(&flow, "B1").y, node(&flow, "B2").y);
        // Either A1<A2 with B2<B1 or A2<A1 with B1<B2 avoids crossing A1->B2 and A2->B1.
        assert!((a1 < a2 && b2 < b1) || (a2 < a1 && b1 < b2), "crossed: A=({a1},{a2}) B=({b1},{b2})");
    }

    #[test]
    fn rank_tightening_places_late_sources_near_their_targets() {
        // X feeds directly into D (rank 3) and X1 -> X2 feeds D: tightening pulls
        // X to rank 2 and X1/X2 to ranks 1/2 instead of pinning them at rank 0.
        let flow = flow_of("flowchart LR\nA --> B --> C --> D\nX --> D\nX1 --> X2 --> D");
        assert!((node(&flow, "X").x - node(&flow, "C").x).abs() < 1.0, "X should share rank with C");
        assert!((node(&flow, "X2").x - node(&flow, "C").x).abs() < 1.0, "X2 should share rank with C");
        assert!((node(&flow, "X1").x - node(&flow, "B").x).abs() < 1.0, "X1 should share rank with B");
        // No dummy nodes needed on X --> D or X2 --> D (at most 1 rank-band stub).
        assert!(flow.edges[3].points.len() <= 3);
        assert!(flow.edges[5].points.len() <= 3);
    }

    #[test]
    fn cycle_removal_starts_from_sources_regardless_of_declaration_order() {
        let flow = flow_of("flowchart LR\nC --> B\nB --> C\nA --> B");
        assert!(node(&flow, "A").x < node(&flow, "B").x && node(&flow, "B").x < node(&flow, "C").x);
        // Entry source declared last still drives A -> B -> C -> D with D -> B as back edge.
        let flow = flow_of("flowchart LR\nD --> B\nB --> C --> D\nA --> B");
        let xs: Vec<f32> = ["A", "B", "C", "D"].iter().map(|id| node(&flow, id).x).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    }

    #[test]
    fn flowchart_classdef_style_and_inline_class_apply_colors() {
        let flow = flow_of(
            "flowchart LR
            classDef warn fill:#fff3cd,stroke:#856404,color:#222
            classDef db fill:lightblue
            subgraph Data
                A[API]:::warn --> B[(DB)]
            end
            class B db
            style B stroke:#00f
            style Data fill:#eef,stroke:#88a",
        );
        assert_eq!(node(&flow, "A").style, Style { fill: Some([255, 243, 205]), stroke: Some([133, 100, 4]), color: Some([34, 34, 34]) });
        assert_eq!(node(&flow, "B").style, Style { fill: Some([173, 216, 230]), stroke: Some([0, 0, 255]), color: None });
        assert_eq!(flow.groups[0].style, Style { fill: Some([238, 238, 255]), stroke: Some([136, 136, 170]), color: None });
    }

    #[test]
    fn circle_cross_and_bidirectional_text_edges_parse() {
        let flow = flow_of("flowchart LR\nA --o|one| B\nB --x|two| C\nC o--o|three| D\nD x--x E\nE <-- four --> F\nF -- five --o G");
        let summary: Vec<(&str, Head, bool)> = flow.edges.iter().map(|e| (e.label.as_str(), e.head, e.both)).collect();
        assert_eq!(
            summary,
            [
                ("one", Head::Circle, false),
                ("two", Head::Cross, false),
                ("three", Head::Circle, true),
                ("", Head::Cross, true),
                ("four", Head::Arrow, true),
                ("five", Head::Circle, false),
            ]
        );
    }

    #[test]
    fn rank_gaps_widen_only_where_long_edge_labels_sit() {
        let flow = flow_of("flowchart LR\nA -->|A very long edge label indeed| B --> C");
        let (a, b, c) = (node(&flow, "A"), node(&flow, "B"), node(&flow, "C"));
        let gap_ab = (b.x - b.w / 2.0) - (a.x + a.w / 2.0);
        let gap_bc = (c.x - c.w / 2.0) - (b.x + b.w / 2.0);
        assert!(gap_ab > gap_bc + 100.0, "gap_ab={gap_ab} should exceed gap_bc={gap_bc}");
        assert!((gap_bc - 44.0).abs() < 0.1, "unlabeled gap={gap_bc}");
    }

    #[test]
    fn frontmatter_is_skipped_and_quoted_percent_is_kept() {
        let flow = flow_of("---\ntitle: Demo\n---\nflowchart LR\nA[\"100%% ready\"] --> B %% trailing comment");
        assert_eq!(flow.title, "Demo");
        assert_eq!(node(&flow, "A").label, "100%% ready");
        assert_eq!(flow.nodes.len(), 2);
        assert!(node(&flow, "A").x < node(&flow, "B").x);
        assert!(node(&flow, "A").y - node(&flow, "A").h / 2.0 >= measure("Demo").1 + 12.0);
        let map = flow_of("---\ntitle: \"Map Title\"\n---\nmindmap\n  root\n    child");
        assert_eq!(map.title, "Map Title");
        assert_eq!(map.nodes.len(), 2);
        let Diagram::Sequence(seq) = parse("sequenceDiagram\ntitle Login flow\nA->>B: hi", &measure) else { panic!() };
        assert_eq!(seq.title, "Login flow");
        assert!(seq.top > 0.0);
    }

    #[test]
    fn dense_subgraph_flowchart_splits_newlines_keeps_groups_clean_and_separates_labels() {
        let flow = flow_of(
            r#"flowchart LR
    subgraph Clients["Client Layer"]
        UI["Web Interfaces\n(Portal / Dashboards / APIs)"]
    end
    subgraph Data["Data & Retrieval Layer"]
        DOC[("Document Storages\n(Object Store / Metadata DB)")]
        IDX[("Search Indexes\n(Full-Text & Vector Index)")]
    end
    subgraph Compute["Compute Layer"]
        AIC["AI Compute\n(GPU Cluster / Inference & Training)"]
        BIOC["Bioinformatic Compute\n(HPC / Sequencing & Genomics Pipelines)"]
    end
    UI <-->|"Queries & Results"| IDX
    UI <-->|"Upload / Download / View"| DOC
    UI -->|"Prompts & Inference Requests"| AIC
    UI -->|"Submit Jobs & Monitor Runs"| BIOC
    DOC -->|"Ingestion & Indexing"| IDX
    DOC <-->|"Datasets, Weights & Outputs"| AIC
    DOC <-->|"Raw Reads, BAM/VCF & Results"| BIOC
    AIC <-->|"Embeddings & RAG Context"| IDX
    BIOC -->|"Derived Annotations & Reports"| IDX"#,
        );
        // `\n` becomes a real line break.
        assert_eq!(node(&flow, "UI").label, "Web Interfaces\n(Portal / Dashboards / APIs)");
        assert_eq!(node(&flow, "DOC").label, "Document Storages\n(Object Store / Metadata DB)");
        // Subgraph boxes stay inside the 12 px margin and never overlap each other.
        for (i, a) in flow.groups.iter().enumerate() {
            assert!(a.rect.0 >= 11.9 && a.rect.1 >= 11.9 && a.rect.2 <= flow.size.0 && a.rect.3 <= flow.size.1);
            for b in &flow.groups[i + 1..] {
                assert!(!rects_overlap(a.rect, b.rect), "{a:?} overlaps {b:?}");
            }
        }
        // Unrelated long edges (`UI <-> IDX`, `DOC -> IDX`) do not slice through Compute Layer.
        let compute = flow.groups.iter().find(|g| g.title == "Compute Layer").unwrap().rect;
        for label in ["Queries & Results", "Ingestion & Indexing"] {
            let edge = flow.edges.iter().find(|e| e.label == label).unwrap();
            for &(x, y) in &edge.points {
                assert!(!(x > compute.0 && x < compute.2 && y > compute.1 && y < compute.3), "{label} passes through Compute Layer at ({x},{y})");
            }
        }
        // Edge labels do not overlap each other.
        let label_rects: Vec<(String, (f32, f32, f32, f32))> = flow
            .edges
            .iter()
            .filter(|e| !e.label.is_empty())
            .map(|e| {
                let (w, h) = measure(&e.label);
                (e.label.clone(), (e.label_at.0 - w / 2.0, e.label_at.1 - h / 2.0, e.label_at.0 + w / 2.0, e.label_at.1 + h / 2.0))
            })
            .collect();
        for (i, (la, ra)) in label_rects.iter().enumerate() {
            for (lb, rb) in &label_rects[i + 1..] {
                assert!(!rects_overlap(*ra, *rb), "edge labels {la:?} ({ra:?}) and {lb:?} ({rb:?}) overlap");
            }
        }
    }

    #[test]
    fn subgraph_local_direction_overrides_parent_direction() {
        // LR parent with TB subgraphs linked by subgraph IDs.
        let flow = flow_of(
            "flowchart LR
            subgraph A
                direction TB
                a1 --> a2 --> a3
            end
            subgraph B
                direction TB
                b1 --> b2
            end
            A --> B",
        );
        assert!(node(&flow, "a1").y < node(&flow, "a2").y && node(&flow, "a2").y < node(&flow, "a3").y);
        assert!(node(&flow, "b1").y < node(&flow, "b2").y);
        assert!(flow.groups[0].rect.2 < flow.groups[1].rect.0);
        assert!(!rects_overlap(flow.groups[0].rect, flow.groups[1].rect));

        // TB parent with LR subgraphs and cross-boundary node edges.
        let flow = flow_of(
            "flowchart TB
            start --> a1
            subgraph Top
                direction LR
                a1 --> a2 --> a3
            end
            a3 --> finish",
        );
        assert!(node(&flow, "a1").x < node(&flow, "a2").x && node(&flow, "a2").x < node(&flow, "a3").x);
        assert!(node(&flow, "start").y < node(&flow, "a1").y && node(&flow, "a3").y < node(&flow, "finish").y);
        assert_eq!(flow.nodes.len(), 5);
        assert_eq!(flow.edges.len(), 4);

        // Nested local directions: TB -> LR -> TB.
        let flow = flow_of(
            "flowchart TB
            subgraph Outer
                direction LR
                subgraph Inner
                    direction TB
                    i1 --> i2
                end
                Inner --> x
            end",
        );
        assert!(node(&flow, "i1").y < node(&flow, "i2").y);
        assert!(node(&flow, "i1").x < node(&flow, "x").x);
        let (outer, inner) = (flow.groups[0].rect, flow.groups[1].rect);
        assert!(outer.0 < inner.0 && outer.1 < inner.1 && outer.2 > inner.2 && outer.3 > inner.3);
    }

    #[test]
    fn edges_between_subgraphs_connect_their_boxes_without_duplicate_nodes() {
        let flow = flow_of(
            "flowchart LR
            subgraph Windows
                W1[Verwaltung]
                W2[Windows PCs]
            end
            subgraph Labor
                L1[Laborgeräte]
                L2[Windows 98]
            end
            Windows -->|sync| Labor
            Labor --> Windows",
        );
        let ids: Vec<&str> = flow.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["W1", "W2", "L1", "L2"]);
        assert_eq!(flow.groups.len(), 2);
        let (win, lab) = (flow.groups[0].rect, flow.groups[1].rect);
        assert!(win.2 < lab.0, "{win:?} not left of {lab:?}");
        assert_eq!(flow.edges.len(), 2);
        assert_eq!(flow.edges[0].label, "sync");
        assert!((flow.edges[0].points[0].0 - win.2).abs() < 0.1 && (flow.edges[0].points[1].0 - lab.0).abs() < 0.1);
        assert!((flow.edges[1].points[0].0 - lab.0).abs() < 0.1 && (flow.edges[1].points[1].0 - win.2).abs() < 0.1);

        // Forward reference and node-to-subgraph with explicit subgraph ID.
        let flow = flow_of(
            "flowchart TB
            start --> g1
            subgraph g1 [Group One]
                a1 --> a2
            end",
        );
        let ids: Vec<&str> = flow.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["start", "a1", "a2"]);
        let s = node(&flow, "start");
        let g = flow.groups[0].rect;
        assert!(s.y + s.h / 2.0 < g.1);
        assert_eq!(flow.edges.len(), 2);
        let to_group = &flow.edges[1];
        assert!((to_group.points[1].1 - g.1).abs() < 0.1);
    }

    #[test]
    fn invisible_links_order_nodes_without_drawing_a_visible_edge() {
        let flow = flow_of("flowchart LR\nA ~~~ B ~~~~ C");
        assert_eq!(flow.nodes.len(), 3);
        assert!(node(&flow, "A").x < node(&flow, "B").x && node(&flow, "B").x < node(&flow, "C").x);
        assert_eq!(flow.edges.len(), 2);
        assert!(flow.edges.iter().all(|e| e.line == Line::Invisible && e.head == Head::None));
    }

    #[test]
    fn direction_accepts_lowercase_and_trailing_semicolon() {
        let lr = flow_of("flowchart lr;\nA --> B");
        assert!(node(&lr, "A").x < node(&lr, "B").x);
        let rl = flow_of("graph RL;\nA --> B");
        assert!(node(&rl, "A").x > node(&rl, "B").x);
        let bt = flow_of("flowchart\ndirection bt;\nA --> B");
        assert!(node(&bt, "A").y > node(&bt, "B").y);
    }

    #[test]
    fn hyphenated_node_ids_and_edges_coexist() {
        let flow = flow_of("flowchart LR\napi-gw[API Gateway] --> auth-svc[Auth]\nauth-svc-.->db-1[(DB)]");
        let ids: Vec<&str> = flow.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["api-gw", "auth-svc", "db-1"]);
        assert_eq!(node(&flow, "api-gw").label, "API Gateway");
        assert_eq!(node(&flow, "db-1").shape, Shape::Cylinder);
        assert_eq!(flow.edges.len(), 2);
        assert!(node(&flow, "api-gw").x < node(&flow, "auth-svc").x && node(&flow, "auth-svc").x < node(&flow, "db-1").x);
    }

    #[test]
    fn a_flowchart_has_its_shapes_labels_and_edges() {
        let flow = flow_of("flowchart TD\n  A[Start] --> B{Is it?}\n  B -->|Yes| C(Round)\n  B -- No --> D([Stadium])\n  C & D -.-> E((Done)) %% end\n  E ==> F[\"Quoted [x]\"]; F --- A\n  classDef red fill:#f00\n");
        let shapes: Vec<(&str, &str, Shape)> = flow.nodes.iter().map(|n| (n.id.as_str(), n.label.as_str(), n.shape)).collect();
        assert_eq!(shapes, [
            ("A", "Start", Shape::Rect),
            ("B", "Is it?", Shape::Diamond),
            ("C", "Round", Shape::Round),
            ("D", "Stadium", Shape::Stadium),
            ("E", "Done", Shape::Circle),
            ("F", "Quoted [x]", Shape::Rect),
        ]);
        let edges: Vec<(&str, Line, Head)> = flow.edges.iter().map(|e| (e.label.as_str(), e.line, e.head)).collect();
        assert_eq!(edges, [
            ("", Line::Solid, Head::Arrow),
            ("Yes", Line::Solid, Head::Arrow),
            ("No", Line::Solid, Head::Arrow),
            ("", Line::Dotted, Head::Arrow),
            ("", Line::Dotted, Head::Arrow),
            ("", Line::Thick, Head::Arrow),
            ("", Line::Solid, Head::None),
        ]);
        // Top to bottom: each edge but the one back to A goes down.
        assert!(node(&flow, "A").y < node(&flow, "B").y && node(&flow, "B").y < node(&flow, "C").y && node(&flow, "E").y < node(&flow, "F").y);
        // C and D share a rank, side by side without overlapping.
        let (c, d) = (node(&flow, "C"), node(&flow, "D"));
        assert_eq!(c.y, d.y);
        assert!((c.x - d.x).abs() >= (c.w + d.w) / 2.0);
        // Every point inside the drawing.
        for p in flow.edges.iter().flat_map(|e| &e.points) {
            assert!(p.0 >= 0.0 && p.1 >= 0.0 && p.0 <= flow.size.0 && p.1 <= flow.size.1, "{p:?} outside {:?}", flow.size);
        }
    }

    #[test]
    fn left_to_right_puts_ranks_along_x_and_long_edges_bend_through_dummies() {
        let flow = flow_of("graph LR\nA --> B --> C --> D\nA --> D\nD --> A");
        let xs: Vec<f32> = ["A", "B", "C", "D"].iter().map(|id| node(&flow, id).x).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
        // A to D spans three ranks: its ends and two dummies, each crossed
        // straight through its rank.
        let long = &flow.edges[3].points;
        assert_eq!(long.len(), 6);
        assert!(long[1].1 == long[2].1 && long[3].1 == long[4].1 && long[1].0 < long[2].0);
        // D to A was a back edge: it is drawn from D to A all the same.
        let back = &flow.edges[4];
        assert!(back.points.first().unwrap().0 > back.points.last().unwrap().0);
    }

    /// Edges whose segments pass through a node other than their own ends.
    fn crossings(flow: &Flow, ends: &[(&str, &str)]) -> Vec<String> {
        let mut out = Vec::new();
        for (edge, &(from, to)) in flow.edges.iter().zip(ends) {
            for n in flow.nodes.iter().filter(|n| n.id != from && n.id != to) {
                let (x0, y0, x1, y1) = (n.x - n.w / 2.0, n.y - n.h / 2.0, n.x + n.w / 2.0, n.y + n.h / 2.0);
                let hit = edge.points.windows(2).any(|s| {
                    (0..=64).any(|i| {
                        let t = i as f32 / 64.0;
                        let (x, y) = (s[0].0 + (s[1].0 - s[0].0) * t, s[0].1 + (s[1].1 - s[0].1) * t);
                        x > x0 && x < x1 && y > y0 && y < y1
                    })
                });
                if hit {
                    out.push(format!("{from}->{to} through {}", n.id));
                }
            }
        }
        out
    }

    #[test]
    fn long_edges_pass_beside_the_nodes_of_the_ranks_they_skip() {
        let source = "graph TD\nA --> B --> C --> D\nA --> D\nA --> X[A very wide node in the middle] --> D\nB --> Y[Another wide one] --> D\nA --> Z --> D";
        let flow = flow_of(source);
        let ends = [("A", "B"), ("B", "C"), ("C", "D"), ("A", "D"), ("A", "X"), ("X", "D"), ("B", "Y"), ("Y", "D"), ("A", "Z"), ("Z", "D")];
        assert_eq!(crossings(&flow, &ends), Vec::<String>::new());
        let flow = flow_of(&source.replace("TD", "LR"));
        assert_eq!(crossings(&flow, &ends), Vec::<String>::new());
    }

    #[test]
    fn class_diagrams_box_members_and_point_relations_at_their_marks() {
        let flow = flow_of("classDiagram\nclass Animal {\n  +String name\n  +eat()\n}\nAnimal <|-- Duck\nDuck : +swim()\nDuck \"1\" *-- \"2\" Wing : has\nDuck ..> Pond");
        assert_eq!(node(&flow, "Animal").label, "Animal\n+String name\n+eat()");
        assert_eq!(node(&flow, "Duck").label, "Duck\n+swim()");
        assert_eq!((node(&flow, "Animal").rule, node(&flow, "Pond").rule), (1, 0));
        // Duck inherits Animal: Animal above, and the arrow ends there.
        let (animal, duck) = (node(&flow, "Animal"), node(&flow, "Duck"));
        assert!(animal.y < duck.y);
        assert!(flow.edges[0].points.last().unwrap().1 < flow.edges[0].points[0].1);
        assert_eq!((flow.edges[0].line, flow.edges[0].head), (Line::Solid, Head::Arrow));
        assert_eq!((flow.edges[1].label.as_str(), flow.edges[1].head), ("has 1 : 2", Head::Circle));
        assert_eq!((flow.edges[2].line, flow.edges[2].head), (Line::Dotted, Head::Arrow));
    }

    #[test]
    fn er_diagrams_label_relations_with_cardinalities() {
        let flow = flow_of("erDiagram\nCUSTOMER ||--o{ ORDER : places\nORDER {\n  int id PK \"the key\"\n  string note\n}\nORDER }|..|| PRODUCT : lists");
        assert_eq!(node(&flow, "ORDER").label, "ORDER\nint id PK\nstring note");
        assert_eq!((node(&flow, "ORDER").rule, node(&flow, "CUSTOMER").rule), (1, 0));
        assert_eq!(flow.edges[0].label, "places\n1 : 0..*");
        assert_eq!((flow.edges[1].label.as_str(), flow.edges[1].line), ("lists\n1..* : 1", Line::Dotted));
        let lr = flow_of("erDiagram\ndirection LR\nCUSTOMER ||--o{ ORDER : places");
        assert!(node(&lr, "CUSTOMER").x < node(&lr, "ORDER").x);
    }

    #[test]
    fn a_mindmap_is_its_tree() {
        let flow = flow_of("mindmap\n  root((Plan))\n    Build\n      Kernels\n    Test\n  ::icon(fa fa-book)");
        let labels: Vec<&str> = flow.nodes.iter().map(|n| n.label.as_str()).collect();
        assert_eq!(labels, ["Plan", "Build", "Kernels", "Test"]);
        assert_eq!(flow.nodes[0].shape, Shape::Circle);
        assert_eq!(flow.edges.len(), 3);
        // Left to right: each level further along x.
        assert!(flow.nodes[0].x < flow.nodes[1].x && flow.nodes[1].x < flow.nodes[2].x);
        assert_eq!(flow.nodes[1].x, flow.nodes[3].x);
    }

    #[test]
    fn a_subgraph_boxes_its_members() {
        let flow = flow_of("flowchart TB\nsubgraph one [First group]\n  a1 --> a2\nend\nc --> a1");
        assert_eq!(flow.groups.len(), 1);
        assert_eq!(flow.groups[0].title, "First group");
        let (x0, y0, x1, y1) = flow.groups[0].rect;
        for id in ["a1", "a2"] {
            let n = node(&flow, id);
            assert!(n.x - n.w / 2.0 >= x0 && n.x + n.w / 2.0 <= x1 && n.y - n.h / 2.0 >= y0 && n.y + n.h / 2.0 <= y1);
        }
        let c = node(&flow, "c");
        assert!(!(c.x >= x0 && c.x <= x1 && c.y >= y0 && c.y <= y1));
    }

    fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
    }

    #[test]
    fn subgraph_boxes_do_not_overlap() {
        // Disconnected subgraphs and standalone node in LR.
        let flow = flow_of(
            "flowchart LR
            subgraph Windows
                W1[Verwaltung]
                W2[Windows PCs]
            end
            subgraph Labor
                L1[Laborgeräte]
                L2[Windows 98]
                L3[Sequencing]
            end
            subgraph Bioinformatik
                B1[Workstations]
                B2[Linux]
                B3[MacOS]
                B4[Computeserver]
                B5[Cloud]
            end
            subgraph Services
                SV1[KI im Einkauf]
                SV2[Dashboards]
            end
            SAP[SAP]",
        );
        assert_eq!(flow.groups.len(), 4);
        for (i, a) in flow.groups.iter().enumerate() {
            assert!(a.rect.0 >= 0.0 && a.rect.1 >= 0.0 && a.rect.2 <= flow.size.0 && a.rect.3 <= flow.size.1, "{a:?} outside {:?}", flow.size);
            assert!(a.rect.2 - a.rect.0 >= measure(&a.title).0 + 12.0 - 0.1);
            for b in &flow.groups[i + 1..] {
                assert!(!rects_overlap(a.rect, b.rect), "{a:?} overlaps {b:?}");
            }
        }
        let sap = node(&flow, "SAP");
        let sap_rect = (sap.x - sap.w / 2.0, sap.y - sap.h / 2.0, sap.x + sap.w / 2.0, sap.y + sap.h / 2.0);
        for g in &flow.groups {
            assert!(!rects_overlap(g.rect, sap_rect), "{g:?} overlaps SAP {sap_rect:?}");
        }

        // Chained and branching subgraphs across ranks in LR, RL, TB and BT.
        for dir in ["LR", "RL", "TB", "BT"] {
            let flow = flow_of(&format!(
                "flowchart {dir}
                subgraph A [Long title for group A]
                    A1[x] --> A2[y]
                    A1 --> A3[z]
                    A1 --> A4[w]
                end
                subgraph B [Group B]
                    B1[b]
                end
                subgraph C [Group C]
                    C1[c]
                end
                A2 --> C1"
            ));
            assert_eq!(flow.groups.len(), 3);
            for (i, a) in flow.groups.iter().enumerate() {
                assert!(a.rect.2 - a.rect.0 >= measure(&a.title).0 + 12.0 - 0.1, "{dir}: {a:?} too narrow");
                for b in &flow.groups[i + 1..] {
                    assert!(!rects_overlap(a.rect, b.rect), "{dir}: {a:?} overlaps {b:?}");
                }
            }
        }

        // Nested subgraphs: outer wraps inner with room for its title, siblings stay separate.
        let flow = flow_of(
            "flowchart LR
            subgraph Outer
                subgraph InnerA
                    a1 --> a2
                end
                subgraph InnerB
                    b1
                end
            end
            subgraph Outside
                o1
            end",
        );
        assert_eq!(flow.groups.len(), 4);
        let outer = flow.groups[0].rect;
        let inner_a = flow.groups[1].rect;
        let inner_b = flow.groups[2].rect;
        let outside = flow.groups[3].rect;
        for inner in [inner_a, inner_b] {
            assert!(outer.0 < inner.0 && outer.1 < inner.1 - measure("Outer").1 && outer.2 > inner.2 && outer.3 > inner.3);
        }
        assert!(!rects_overlap(inner_a, inner_b), "{inner_a:?} overlaps {inner_b:?}");
        assert!(!rects_overlap(outer, outside), "{outer:?} overlaps {outside:?}");
    }

    #[test]
    fn a_state_diagram_becomes_a_flowchart_with_start_and_end() {
        let flow = flow_of("stateDiagram-v2\n[*] --> Still\nstate \"Moving fast\" as Moving\nStill --> Moving : push\nMoving --> Still\nMoving --> [*]");
        let ids: Vec<&str> = flow.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["[*]start1", "Still", "Moving", "[*]end1"]);
        assert_eq!(node(&flow, "Moving").label, "Moving fast");
        assert_eq!(flow.nodes[0].shape, Shape::Dot);
        assert_eq!(flow.edges[1].label, "push");
    }

    #[test]
    fn sequence_activations_and_participant_boxes_layout() {
        let Diagram::Sequence(seq) = parse(
            "sequenceDiagram
            box lightblue Backend
                participant API
                participant DB
            end
            Client->>+API: request
            API->>DB: query
            activate DB
            DB-->>API: rows
            deactivate DB
            API-->>-Client: response",
            &measure,
        ) else {
            panic!()
        };
        assert_eq!(seq.boxes.len(), 1);
        assert_eq!(seq.boxes[0].title, "Backend");
        assert_eq!(seq.boxes[0].style.fill, Some([173, 216, 230]));
        assert!(seq.boxes[0].rect.0 < seq.lanes[0].x && seq.boxes[0].rect.2 > seq.lanes[1].x);
        assert_eq!(seq.activations.len(), 2);
        for &(_, y0, y1) in &seq.activations {
            assert!(y1 > y0);
        }
    }

    #[test]
    fn sequence_empty_frame_long_loop_and_side_notes_stay_in_bounds() {
        // Empty frame without lanes does not panic.
        let Diagram::Sequence(empty) = parse("sequenceDiagram\nloop Empty\nend", &measure) else { panic!() };
        assert_eq!(empty.steps.len(), 1);
        assert!(empty.size.0 > 0.0);

        let Diagram::Sequence(seq) = parse(
            "sequenceDiagram\nparticipant A\nparticipant B\nNote left of A: Wide note on the left\nNote right of B: Wide note on the right\nB->>B: Very long self message text",
            &measure,
        ) else {
            panic!()
        };
        let (ax, bx) = (seq.lanes[0].x, seq.lanes[1].x);
        let Step::Note { rect: left_r, .. } = &seq.steps[0] else { panic!() };
        let Step::Note { rect: right_r, .. } = &seq.steps[1] else { panic!() };
        let Step::Loop { x: lx, text: lt, .. } = &seq.steps[2] else { panic!() };
        assert!(left_r.0 >= 11.9 && left_r.2 < ax, "left note {left_r:?} vs A at {ax}");
        assert!(right_r.0 > bx && right_r.2 <= seq.size.0, "right note {right_r:?} vs B at {bx}");
        assert!(lx + 40.0 + measure(lt).0 <= seq.size.0, "loop text clips {:?}", seq.size);
    }

    #[test]
    fn a_sequence_has_lanes_messages_notes_and_frames() {
        let Diagram::Sequence(seq) = parse(
            "sequenceDiagram\nautonumber\nparticipant A as Alice\nactor B as Bob\nA->>B: Hello Bob\nB-->>A: Hi\nloop Every minute\n  A->>A: think\nend\nalt yes\n  A-xB: no\nelse no\n  Note over A,B: both\nend",
            &measure,
        ) else {
            panic!()
        };
        assert_eq!(seq.lanes.iter().map(|l| (l.label.as_str(), l.actor)).collect::<Vec<_>>(), [("Alice", false), ("Bob", true)]);
        let kinds: Vec<String> = seq.steps.iter().map(|s| match s {
            Step::Message { text, dashed, .. } => format!("message {text} {dashed}"),
            Step::Loop { text, .. } => format!("loop {text}"),
            Step::Note { text, .. } => format!("note {text}"),
            Step::Frame { kind, label, sections, .. } => format!("frame {kind} {label} {}", sections.len()),
        }).collect();
        assert_eq!(kinds, ["message 1. Hello Bob false", "message 2. Hi true", "frame loop Every minute 0", "loop 3. think", "frame alt yes 1", "message 4. no false", "note both"]);
        let ys: Vec<f32> = seq.steps.iter().filter_map(|s| match s { Step::Message { y, .. } | Step::Loop { y, .. } => Some(*y), _ => None }).collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]));
        assert!(seq.lanes[1].x - seq.lanes[0].x >= 120.0);
    }

    #[test]
    fn a_pie_has_slices_and_others_are_unsupported() {
        let Diagram::Pie(pie) = parse("pie title Pets\n\"Dogs\" : 386\n\"Cats\" : 85.5\n\"None\" : 0", &measure) else { panic!() };
        assert_eq!(pie.title, "Pets");
        assert_eq!(pie.slices, [("Dogs".to_string(), 386.0), ("Cats".to_string(), 85.5)]);
        assert!(matches!(parse("sankey-beta\nA,B,1", &measure), Diagram::Unsupported(kind) if kind == "sankey-beta"));
    }

    #[test]
    fn answers_are_cut_at_closed_mermaid_fences() {
        let text = "Here:\n\n```mermaid\ngraph TD\nA-->B\n```\nAfter.\n```mermaid\ngraph TD\nC";
        let parts = split(text);
        assert_eq!(parts, [(false, "Here:\n\n"), (true, "graph TD\nA-->B\n"), (false, "After.\n```mermaid\ngraph TD\nC")]);
        assert_eq!(split("plain"), [(false, "plain")]);
        // Case-insensitive info string, trailing attributes, and no mixed fence chars.
        assert_eq!(split("```Mermaid title=x\ngraph LR\nA-->B\n```\n"), [(true, "graph LR\nA-->B\n")]);
        assert_eq!(split("~~~mermaid\npie\n~~~\n"), [(true, "pie\n")]);
        assert_eq!(split("`~`mermaid\npie\n`~`\n"), [(false, "`~`mermaid\npie\n`~`\n")]);
    }
}
