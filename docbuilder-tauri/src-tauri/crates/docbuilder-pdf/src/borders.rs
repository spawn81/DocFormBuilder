//! Bordi e sfondi dei campi disegnati nel contenuto della pagina.
//!
//! Molti moduli non fanno disegnare il riquadro al campo: lo disegnano come tracciato nella pagina.
//! Eliminando o spostando il campo, il riquadro va seguito. Si riconoscono i tracciati
//! (rettangoli `re` o percorsi chiusi `m l l l h`) il cui riquadro coincide con quello del campo.
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, ObjectId};
use std::collections::{HashMap, HashSet};

const PAINT: &[&str] = &["S", "s", "B", "B*", "b", "b*", "f", "F", "f*"];
/// Il riquadro disegnato può stare fuori dal campo fino a questa distanza (punti)...
const MARGIN_OUT: f64 = 5.0;
/// ...o dentro fino a questa.
const MARGIN_IN: f64 = 2.0;

type M = [f64; 6];
const IDENT: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[derive(Debug, Clone)]
struct Sub {
    start: usize,
    /// primo indice dopo l'ultimo operatore del sotto-percorso
    end: usize,
    bbox: [f64; 4],
    is_rect: bool,
    segments: usize,
    closed: bool,
    ctm: M,
}

#[derive(Debug)]
struct PaintedPath {
    subs: Vec<Sub>,
    paint: usize,
}

fn num(o: &Object) -> Option<f64> {
    match o {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r as f64),
        _ => None,
    }
}

fn mul(a: M, b: M) -> M {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn apply(m: M, x: f64, y: f64) -> (f64, f64) {
    (x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5])
}

struct Builder {
    start: usize,
    pts: Vec<(f64, f64)>,
    segments: usize,
    closed: bool,
    ctm: M,
}

impl Builder {
    fn finish(self, end: usize) -> Option<Sub> {
        if self.pts.is_empty() {
            return None;
        }
        let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (x, y) in &self.pts {
            x1 = x1.min(*x);
            y1 = y1.min(*y);
            x2 = x2.max(*x);
            y2 = y2.max(*y);
        }
        let back_to_start = self.pts.first() == self.pts.last();
        Some(Sub {
            start: self.start,
            end,
            bbox: [x1, y1, x2, y2],
            is_rect: false,
            segments: self.segments,
            closed: self.closed || back_to_start,
            ctm: self.ctm,
        })
    }
}

fn analyse(ops: &[Operation]) -> Vec<PaintedPath> {
    let mut out = vec![];
    let mut ctm = IDENT;
    let mut stack: Vec<M> = vec![];
    let mut subs: Vec<Sub> = vec![];
    let mut cur: Option<Builder> = None;
    let flush = |cur: &mut Option<Builder>, subs: &mut Vec<Sub>, end: usize| {
        if let Some(b) = cur.take()
            && let Some(s) = b.finish(end)
        {
            subs.push(s);
        }
    };
    for (i, op) in ops.iter().enumerate() {
        let n: Vec<f64> = op.operands.iter().filter_map(num).collect();
        match op.operator.as_str() {
            "q" => stack.push(ctm),
            "Q" => {
                if let Some(c) = stack.pop() {
                    ctm = c;
                }
            }
            "cm" if n.len() == 6 => ctm = mul([n[0], n[1], n[2], n[3], n[4], n[5]], ctm),
            "m" if n.len() == 2 => {
                flush(&mut cur, &mut subs, i);
                cur = Some(Builder {
                    start: i,
                    pts: vec![apply(ctm, n[0], n[1])],
                    segments: 0,
                    closed: false,
                    ctm,
                });
            }
            "l" if n.len() == 2 => {
                if let Some(b) = cur.as_mut() {
                    b.pts.push(apply(ctm, n[0], n[1]));
                    b.segments += 1;
                }
            }
            "c" if n.len() == 6 => {
                if let Some(b) = cur.as_mut() {
                    b.pts.extend([
                        apply(ctm, n[0], n[1]),
                        apply(ctm, n[2], n[3]),
                        apply(ctm, n[4], n[5]),
                    ]);
                    b.segments += 1;
                }
            }
            "v" | "y" if n.len() == 4 => {
                if let Some(b) = cur.as_mut() {
                    b.pts
                        .extend([apply(ctm, n[0], n[1]), apply(ctm, n[2], n[3])]);
                    b.segments += 1;
                }
            }
            "h" => {
                if let Some(b) = cur.as_mut() {
                    b.closed = true;
                }
            }
            "re" if n.len() == 4 => {
                flush(&mut cur, &mut subs, i);
                let (x1, y1) = apply(ctm, n[0], n[1]);
                let (x2, y2) = apply(ctm, n[0] + n[2], n[1] + n[3]);
                subs.push(Sub {
                    start: i,
                    end: i + 1,
                    bbox: [x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)],
                    is_rect: true,
                    segments: 4,
                    closed: true,
                    ctm,
                });
            }
            p if PAINT.contains(&p) => {
                flush(&mut cur, &mut subs, i);
                if !subs.is_empty() {
                    out.push(PaintedPath {
                        subs: std::mem::take(&mut subs),
                        paint: i,
                    });
                }
            }
            "n" | "W" | "W*" => {
                // tracciati usati come ritaglio: non sono bordi
                if op.operator == "n" {
                    cur = None;
                    subs.clear();
                }
            }
            _ => {}
        }
    }
    out
}

/// Un elemento del contenuto originale (rettangolo, linea, figura o immagine) che si può selezionare, spostare ed eliminare.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentPath {
    /// posizione nell'elenco della pagina originale: prima i tracciati, poi le immagini
    pub index: usize,
    /// [x1, y1, x2, y2] in punti PDF
    pub rect: [f64; 4],
    pub filled: bool,
    pub stroked: bool,
    /// `rect`, `line`, `path` o `image`
    pub kind: &'static str,
}

/// Nomi delle immagini (XObject) usate dalla pagina.
pub fn image_names(doc: &Document, page_id: ObjectId) -> HashSet<Vec<u8>> {
    let mut out = HashSet::new();
    let Ok((res, ids)) = doc.get_page_resources(page_id) else {
        return out;
    };
    let dicts = res
        .into_iter()
        .chain(ids.iter().filter_map(|i| doc.get_dictionary(*i).ok()));
    for d in dicts {
        let xo = match d.get(b"XObject") {
            Ok(Object::Reference(r)) => doc.get_dictionary(*r).ok(),
            Ok(Object::Dictionary(x)) => Some(x),
            _ => None,
        };
        for (name, v) in xo.into_iter().flat_map(|x| x.iter()) {
            let sd = match v {
                Object::Reference(r) => doc.get_object(*r).ok().and_then(|o| match o {
                    Object::Stream(s) => Some(&s.dict),
                    _ => None,
                }),
                _ => None,
            };
            if sd
                .and_then(|d| d.get(b"Subtype").ok())
                .and_then(|s| s.as_name().ok())
                .is_some_and(|n| n == b"Image")
            {
                out.insert(name.clone());
            }
        }
    }
    out
}

/// Operatori `Do` che disegnano un'immagine: indice nell'operazione e matrice in quel punto.
fn image_uses(ops: &[Operation], names: &HashSet<Vec<u8>>) -> Vec<(usize, M)> {
    let mut out = vec![];
    let mut ctm = IDENT;
    let mut stack: Vec<M> = vec![];
    for (i, op) in ops.iter().enumerate() {
        let n: Vec<f64> = op.operands.iter().filter_map(num).collect();
        match op.operator.as_str() {
            "q" => stack.push(ctm),
            "Q" => {
                if let Some(c) = stack.pop() {
                    ctm = c;
                }
            }
            "cm" if n.len() == 6 => ctm = mul([n[0], n[1], n[2], n[3], n[4], n[5]], ctm),
            "Do" => {
                if let Some(Object::Name(nm)) = op.operands.first()
                    && names.contains(nm)
                {
                    out.push((i, ctm));
                }
            }
            _ => {}
        }
    }
    out
}

fn image_bbox(m: M) -> [f64; 4] {
    let pts = [
        apply(m, 0.0, 0.0),
        apply(m, 1.0, 0.0),
        apply(m, 0.0, 1.0),
        apply(m, 1.0, 1.0),
    ];
    let xs = pts.map(|p| p.0);
    let ys = pts.map(|p| p.1);
    [
        xs.iter().copied().fold(f64::MAX, f64::min),
        ys.iter().copied().fold(f64::MAX, f64::min),
        xs.iter().copied().fold(f64::MIN, f64::max),
        ys.iter().copied().fold(f64::MIN, f64::max),
    ]
}

/// Tutti gli elementi selezionabili della pagina: i tracciati dipinti nell'ordine del contenuto, poi le immagini.
pub fn list_content(ops: &[Operation], images: &HashSet<Vec<u8>>) -> Vec<ContentPath> {
    let mut out = vec![];
    for p in analyse(ops) {
        let paint = ops[p.paint].operator.as_str();
        let filled = matches!(paint, "B" | "B*" | "b" | "b*" | "f" | "F" | "f*");
        let stroked = matches!(paint, "S" | "s" | "B" | "B*" | "b" | "b*");
        for s in &p.subs {
            let kind = if s.is_rect {
                "rect"
            } else if s.segments == 1 && !s.closed {
                "line"
            } else {
                "path"
            };
            out.push(ContentPath {
                index: out.len(),
                rect: s.bbox,
                filled,
                stroked,
                kind,
            });
        }
    }
    for (_, m) in image_uses(ops, images) {
        out.push(ContentPath {
            index: out.len(),
            rect: image_bbox(m),
            filled: true,
            stroked: false,
            kind: "image",
        });
    }
    out
}

/// Sposta (`moves`: indice, dx, dy in punti di pagina) ed elimina (`deletes`: indici) elementi del contenuto.
/// Gli indici sono quelli di `list_content` sul contenuto originale. Restituisce quanti elementi ha toccato.
pub fn edit_content(
    ops: &mut Vec<Operation>,
    images: &HashSet<Vec<u8>>,
    moves: &[(usize, f64, f64)],
    deletes: &[usize],
) -> usize {
    let paths = analyse(ops);
    let subs: Vec<Sub> = paths.iter().flat_map(|p| p.subs.clone()).collect();
    let uses = image_uses(ops, images);
    let image = |idx: usize| idx.checked_sub(subs.len()).and_then(|k| uses.get(k));
    let mut removed = vec![false; ops.len()];
    let mut done = 0;
    let mut deleted = HashSet::new();
    for &idx in deletes {
        if let Some(s) = subs.get(idx) {
            removed[s.start..s.end].iter_mut().for_each(|r| *r = true);
        } else if let Some((op, _)) = uses
            .get(idx - subs.len().min(idx))
            .filter(|_| idx >= subs.len())
        {
            removed[*op] = true;
        } else {
            continue;
        }
        deleted.insert(idx);
        done += 1;
    }
    let mut wrap: HashMap<usize, (f64, f64)> = HashMap::new();
    for &(idx, dx, dy) in moves {
        if deleted.contains(&idx) || (dx == 0.0 && dy == 0.0) {
            continue;
        }
        let m = if let Some(s) = subs.get(idx) {
            s.ctm
        } else if let Some((_, m)) = image(idx) {
            *m
        } else {
            continue;
        };
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() < 1e-12 {
            continue;
        }
        let (tx, ty) = ((dx * m[3] - dy * m[2]) / det, (m[0] * dy - m[1] * dx) / det);
        if let Some(s) = subs.get(idx) {
            for op in &mut ops[s.start..s.end] {
                // quante coppie (x, y) ha l'operatore; `re` ha solo l'angolo, poi larghezza e altezza
                let pairs = match op.operator.as_str() {
                    "m" | "l" | "re" => 1,
                    "v" | "y" => 2,
                    "c" => 3,
                    _ => 0,
                };
                for k in 0..pairs {
                    for (j, d) in [(2 * k, tx), (2 * k + 1, ty)] {
                        if let Some(v) = op.operands.get(j).and_then(num) {
                            op.operands[j] = Object::Real((v + d) as f32);
                        }
                    }
                }
            }
        } else if let Some((op, _)) = image(idx) {
            wrap.insert(*op, (tx, ty));
        }
        done += 1;
    }
    if done == 0 {
        return 0;
    }
    // un tracciato rimasto senza forme non deve più disegnare nulla
    let mut to_n = HashSet::new();
    for p in &paths {
        if p.subs.iter().all(|s| removed[s.start]) {
            to_n.insert(p.paint);
        }
    }
    let mut out = Vec::with_capacity(ops.len());
    for (i, op) in ops.drain(..).enumerate() {
        if removed[i] {
            continue;
        }
        if to_n.contains(&i) {
            out.push(Operation::new("n", vec![]));
        } else if let Some((tx, ty)) = wrap.get(&i) {
            out.push(Operation::new("q", vec![]));
            out.push(Operation::new(
                "cm",
                vec![
                    1.into(),
                    0.into(),
                    0.into(),
                    1.into(),
                    Object::Real(*tx as f32),
                    Object::Real(*ty as f32),
                ],
            ));
            out.push(op);
            out.push(Operation::new("Q", vec![]));
        } else {
            out.push(op);
        }
    }
    *ops = out;
    done
}

/// Come `edit_content`, sul contenuto della pagina `page_id` del documento.
pub fn edit_content_on_page(
    doc: &mut Document,
    page_id: ObjectId,
    moves: &[(usize, f64, f64)],
    deletes: &[usize],
) -> Result<usize, lopdf::Error> {
    let images = image_names(doc, page_id);
    let mut content = Content::decode(&doc.get_page_content(page_id))?;
    let n = edit_content(&mut content.operations, &images, moves, deletes);
    if n > 0 {
        doc.change_page_content(page_id, content.encode()?)?;
    }
    Ok(n)
}

pub fn list_content_on_page(
    doc: &Document,
    page_id: ObjectId,
) -> Result<Vec<ContentPath>, lopdf::Error> {
    let images = image_names(doc, page_id);
    Ok(list_content(
        &Content::decode(&doc.get_page_content(page_id))?.operations,
        &images,
    ))
}

/// Solo per esplorare i documenti: descrive i tracciati dipinti vicini a `rect`.
#[doc(hidden)]
pub fn debug_paths(ops: &[Operation], rect: [f64; 4], margin: f64) -> Vec<String> {
    let mut out = vec![];
    for p in analyse(ops) {
        for s in &p.subs {
            let b = s.bbox;
            if b[0] < rect[2] + margin
                && b[2] > rect[0] - margin
                && b[1] < rect[3] + margin
                && b[3] > rect[1] - margin
            {
                out.push(format!(
                    "{} bbox=[{:.1},{:.1},{:.1},{:.1}] rect={} segs={} chiuso={} ops={}..{}",
                    ops[p.paint].operator,
                    b[0],
                    b[1],
                    b[2],
                    b[3],
                    s.is_rect,
                    s.segments,
                    s.closed,
                    s.start,
                    s.end
                ));
            }
        }
    }
    out
}

/// Distanza di ogni lato del tracciato dal lato del campo: positiva se il tracciato sta fuori.
fn margins(sub: &Sub, rect: [f64; 4]) -> [f64; 4] {
    let b = sub.bbox;
    [
        rect[0] - b[0],
        rect[1] - b[1],
        b[2] - rect[2],
        b[3] - rect[3],
    ]
}

fn matches(sub: &Sub, rect: [f64; 4]) -> bool {
    let box_like = sub.is_rect || (sub.closed && sub.segments >= 3);
    box_like
        && margins(sub, rect)
            .iter()
            .all(|d| (-MARGIN_IN..=MARGIN_OUT).contains(d))
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Remove,
    /// Ridisegna il riquadro nelle nuove coordinate (stesso stile di tratto e riempimento).
    Resize([f64; 4]),
}

/// Applica `action` ai tracciati di `ops` che coincidono con `rect`. Restituisce quanti ne ha trovati.
pub fn edit_ops(ops: &mut Vec<Operation>, rect: [f64; 4], action: Action) -> usize {
    let paths = analyse(ops);
    let mut remove = vec![false; ops.len()];
    let mut replace: Vec<(usize, Operation)> = vec![];
    let mut found = 0;
    for p in &paths {
        let hits: Vec<&Sub> = p.subs.iter().filter(|s| matches(s, rect)).collect();
        if hits.is_empty() {
            continue;
        }
        match action {
            Action::Remove => {
                for s in &hits {
                    remove[s.start..s.end].iter_mut().for_each(|r| *r = true);
                    found += 1;
                }
                if hits.len() == p.subs.len() {
                    replace.push((p.paint, Operation::new("n", vec![])));
                }
            }
            Action::Resize(new) => {
                for s in hits {
                    // coordinate locali: CTM con sola scala e traslazione
                    if s.ctm[1].abs() > 1e-9
                        || s.ctm[2].abs() > 1e-9
                        || s.ctm[0].abs() < 1e-9
                        || s.ctm[3].abs() < 1e-9
                    {
                        continue;
                    }
                    let (a, d, e, f) = (s.ctm[0], s.ctm[3], s.ctm[4], s.ctm[5]);
                    // il riquadro mantiene il margine che aveva rispetto al campo
                    let m = margins(s, rect);
                    let target = [new[0] - m[0], new[1] - m[1], new[2] + m[2], new[3] + m[3]];
                    let (lx1, lx2) = ((target[0] - e) / a, (target[2] - e) / a);
                    let (ly1, ly2) = ((target[1] - f) / d, (target[3] - f) / d);
                    let operands = [
                        lx1.min(lx2),
                        ly1.min(ly2),
                        (lx2 - lx1).abs(),
                        (ly2 - ly1).abs(),
                    ]
                    .iter()
                    .map(|v| Object::Real(*v as f32))
                    .collect();
                    remove[s.start..s.end].iter_mut().for_each(|r| *r = true);
                    replace.push((s.start, Operation::new("re", operands)));
                    found += 1;
                }
            }
        }
    }
    if found == 0 {
        return 0;
    }
    let mut out = Vec::with_capacity(ops.len());
    for (i, op) in ops.drain(..).enumerate() {
        if let Some((_, r)) = replace.iter().find(|(idx, _)| *idx == i) {
            out.push(r.clone());
        } else if !remove[i] {
            out.push(op);
        }
    }
    *ops = out;
    found
}

#[derive(Debug, Clone)]
struct Line {
    sub: Sub,
    horizontal: bool,
    /// y per le linee orizzontali, x per le verticali
    pos: f64,
    lo: f64,
    hi: f64,
}

/// Linee singole tracciate con `S`: i possibili lati di un riquadro.
fn single_lines(ops: &[Operation], paths: &[PaintedPath]) -> Vec<Line> {
    let mut out = vec![];
    for p in paths
        .iter()
        .filter(|p| matches!(ops[p.paint].operator.as_str(), "S" | "s"))
    {
        for s in &p.subs {
            if s.is_rect
                || s.closed
                || s.segments != 1
                || s.ctm[1].abs() > 1e-9
                || s.ctm[2].abs() > 1e-9
            {
                continue;
            }
            let [x1, y1, x2, y2] = s.bbox;
            if (y2 - y1) < 0.5 && (x2 - x1) > 1.0 {
                out.push(Line {
                    sub: s.clone(),
                    horizontal: true,
                    pos: (y1 + y2) / 2.0,
                    lo: x1,
                    hi: x2,
                });
            } else if (x2 - x1) < 0.5 && (y2 - y1) > 1.0 {
                out.push(Line {
                    sub: s.clone(),
                    horizontal: false,
                    pos: (x1 + x2) / 2.0,
                    lo: y1,
                    hi: y2,
                });
            }
        }
    }
    out
}

/// Le quattro linee (alto, basso, sinistra, destra) che formano il riquadro del campo, se ci sono tutte.
fn find_four_lines(lines: &[Line], r: [f64; 4]) -> Option<[usize; 4]> {
    // per ogni lato: la linea più vicina al bordo del campo, con margine ammesso e lunghezza compatibile
    let pick = |horizontal: bool, edge: f64, span: (f64, f64)| -> Option<usize> {
        lines
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                let off = l.pos - edge;
                let ok_pos = off.abs() <= MARGIN_OUT.max(MARGIN_IN);
                l.horizontal == horizontal
                    && ok_pos
                    && l.lo >= span.0 - MARGIN_OUT - 1.0
                    && l.lo <= span.0 + 3.0
                    && l.hi <= span.1 + MARGIN_OUT + 1.0
                    && l.hi >= span.1 - 3.0
            })
            .min_by(|a, b| (a.1.pos - edge).abs().total_cmp(&(b.1.pos - edge).abs()))
            .map(|(i, _)| i)
    };
    let top = pick(true, r[3], (r[0], r[2]))?;
    let bottom = pick(true, r[1], (r[0], r[2]))?;
    let left = pick(false, r[0], (r[1], r[3]))?;
    let right = pick(false, r[2], (r[1], r[3]))?;
    // devono stare tutte e quattro nello stesso sistema di coordinate
    let c = lines[top].sub.ctm;
    [bottom, left, right]
        .iter()
        .all(|i| lines[*i].sub.ctm == c)
        .then_some([top, bottom, left, right])
}

/// Sostituisce con un rettangolo ogni riquadro fatto di quattro linee separate che racchiude uno dei `rects`.
/// Le linee condivise tra due campi (celle adiacenti) non si toccano. Restituisce quanti riquadri ha unito.
pub fn unify_line_borders(ops: &mut Vec<Operation>, rects: &[[f64; 4]]) -> usize {
    let paths = analyse(ops);
    let lines = single_lines(ops, &paths);
    if lines.len() < 4 {
        return 0;
    }
    let found: Vec<[usize; 4]> = rects
        .iter()
        .filter_map(|r| find_four_lines(&lines, *r))
        .collect();
    // una linea usata da due riquadri è un lato in comune: quei riquadri restano come sono
    let mut uses = std::collections::HashMap::<usize, usize>::new();
    for f in &found {
        for i in f {
            *uses.entry(*i).or_default() += 1;
        }
    }
    let mut remove = vec![false; ops.len()];
    let mut replace: Vec<(usize, Operation)> = vec![];
    let mut done = 0;
    for f in found.iter().filter(|f| f.iter().all(|i| uses[i] == 1)) {
        let [top, bottom, left, right] = *f;
        let ctm = lines[top].sub.ctm;
        let (a, d, e, g) = (ctm[0], ctm[3], ctm[4], ctm[5]);
        if a.abs() < 1e-9 || d.abs() < 1e-9 {
            continue;
        }
        let (x1, x2) = ((lines[left].pos - e) / a, (lines[right].pos - e) / a);
        let (y1, y2) = ((lines[bottom].pos - g) / d, (lines[top].pos - g) / d);
        let operands = [x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs()]
            .iter()
            .map(|v| Object::Real(*v as f32))
            .collect();
        // il rettangolo prende il posto della prima linea e usa il suo tracciato (stesso stile)
        let first = *f.iter().min_by_key(|i| lines[**i].sub.start).unwrap();
        for i in f {
            let l = &lines[*i];
            remove[l.sub.start..l.sub.end]
                .iter_mut()
                .for_each(|r| *r = true);
        }
        replace.push((lines[first].sub.start, Operation::new("re", operands)));
        done += 1;
    }
    if done == 0 {
        return 0;
    }
    // i tracciati rimasti senza linee non devono più disegnare nulla
    for p in &paths {
        let all_removed = p.subs.iter().all(|s| remove[s.start]);
        let has_replacement = p
            .subs
            .iter()
            .any(|s| replace.iter().any(|(i, _)| *i == s.start));
        if all_removed
            && !has_replacement
            && p.subs
                .iter()
                .all(|s| lines.iter().any(|l| l.sub.start == s.start))
        {
            replace.push((p.paint, Operation::new("n", vec![])));
        }
    }
    let mut out = Vec::with_capacity(ops.len());
    for (i, op) in ops.drain(..).enumerate() {
        if let Some((_, r)) = replace.iter().find(|(idx, _)| *idx == i) {
            out.push(r.clone());
        } else if !remove[i] {
            out.push(op);
        }
    }
    *ops = out;
    done
}

/// Unisce i riquadri a quattro linee di tutte le pagine, rispetto ai campi del documento.
pub fn unify_document(doc: &mut Document) -> usize {
    let mut by_page: std::collections::BTreeMap<u32, Vec<[f64; 4]>> = Default::default();
    for f in crate::acroform::list_fields(doc) {
        for w in &f.widgets {
            by_page.entry(w.page).or_default().push(w.rect);
        }
    }
    let pages = doc.get_pages();
    let mut total = 0;
    for (page, rects) in by_page {
        let Some(pid) = pages.get(&page).copied() else {
            continue;
        };
        let Ok(mut content) = Content::decode(&doc.get_page_content(pid)) else {
            continue;
        };
        let n = unify_line_borders(&mut content.operations, &rects);
        if n > 0
            && let Ok(bytes) = content.encode()
            && doc.change_page_content(pid, bytes).is_ok()
        {
            total += n;
        }
    }
    total
}

/// Come `edit_ops`, sul contenuto della pagina `page_id` del documento.
pub fn edit_page(
    doc: &mut Document,
    page_id: ObjectId,
    rect: [f64; 4],
    action: Action,
) -> Result<usize, lopdf::Error> {
    let mut content = Content::decode(&doc.get_page_content(page_id))?;
    let n = edit_ops(&mut content.operations, rect, action);
    if n > 0 {
        doc.change_page_content(page_id, content.encode()?)?;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(name: &str, v: &[f64]) -> Operation {
        Operation::new(name, v.iter().map(|x| Object::Real(*x as f32)).collect())
    }

    fn names(ops: &[Operation]) -> Vec<&str> {
        ops.iter().map(|o| o.operator.as_str()).collect()
    }

    #[test]
    fn rimuove_un_rettangolo_e_lascia_gli_altri() {
        let mut ops = vec![
            op("re", &[10.0, 10.0, 100.0, 20.0]),
            op("re", &[200.0, 10.0, 50.0, 20.0]),
            op("S", &[]),
        ];
        assert_eq!(
            edit_ops(&mut ops, [10.0, 10.0, 110.0, 30.0], Action::Remove),
            1
        );
        assert_eq!(names(&ops), ["re", "S"]);
        assert_eq!(ops[0].operands[0], Object::Real(200.0));
    }

    #[test]
    fn se_resta_solo_il_bordo_del_campo_il_tracciato_diventa_n() {
        let mut ops = vec![op("re", &[10.0, 10.0, 100.0, 20.0]), op("S", &[])];
        edit_ops(&mut ops, [10.0, 10.0, 110.0, 30.0], Action::Remove);
        assert_eq!(names(&ops), ["n"]);
    }

    #[test]
    fn riconosce_un_percorso_chiuso_con_tolleranza() {
        let mut ops = vec![
            op("m", &[10.5, 10.0]),
            op("l", &[110.0, 10.0]),
            op("l", &[110.0, 30.5]),
            op("l", &[10.0, 30.0]),
            op("h", &[]),
            op("S", &[]),
        ];
        assert_eq!(
            edit_ops(&mut ops, [10.0, 10.0, 110.0, 30.0], Action::Remove),
            1
        );
        assert_eq!(names(&ops), ["n"]);
    }

    #[test]
    fn una_linea_singola_non_e_un_riquadro() {
        let mut ops = vec![
            op("m", &[10.0, 10.0]),
            op("l", &[110.0, 10.0]),
            op("S", &[]),
        ];
        assert_eq!(
            edit_ops(&mut ops, [10.0, 10.0, 110.0, 30.0], Action::Remove),
            0
        );
        assert_eq!(names(&ops), ["m", "l", "S"]);
    }

    #[test]
    fn i_tracciati_di_ritaglio_non_si_toccano() {
        let mut ops = vec![
            op("re", &[10.0, 10.0, 100.0, 20.0]),
            op("W*", &[]),
            op("n", &[]),
        ];
        assert_eq!(
            edit_ops(&mut ops, [10.0, 10.0, 110.0, 30.0], Action::Remove),
            0
        );
        assert_eq!(names(&ops), ["re", "W*", "n"]);
    }

    #[test]
    fn tiene_conto_della_matrice_di_trasformazione() {
        // cm: scala 2 e traslazione (5, 5): il rettangolo locale (0,0,50,10) diventa (5,5)-(105,25)
        let mut ops = vec![
            op("q", &[]),
            op("cm", &[2.0, 0.0, 0.0, 2.0, 5.0, 5.0]),
            op("re", &[0.0, 0.0, 50.0, 10.0]),
            op("S", &[]),
            op("Q", &[]),
        ];
        assert_eq!(
            edit_ops(&mut ops, [5.0, 5.0, 105.0, 25.0], Action::Remove),
            1
        );
    }

    #[test]
    fn riconosce_un_riquadro_con_margine_e_lo_mantiene_spostandolo() {
        // riquadro 3 punti più grande del campo su ogni lato
        let mut ops = vec![op("re", &[7.0, 7.0, 106.0, 26.0]), op("S", &[])];
        assert_eq!(
            edit_ops(
                &mut ops,
                [10.0, 10.0, 110.0, 30.0],
                Action::Resize([50.0, 60.0, 150.0, 80.0])
            ),
            1
        );
        let v: Vec<f64> = ops[0].operands.iter().filter_map(num).collect();
        assert_eq!(v, vec![47.0, 57.0, 106.0, 26.0]);
        // un riquadro molto più grande (una cella) non è il bordo del campo
        let mut ops = vec![op("re", &[0.0, 0.0, 300.0, 100.0]), op("S", &[])];
        assert_eq!(
            edit_ops(&mut ops, [10.0, 10.0, 110.0, 30.0], Action::Remove),
            0
        );
    }

    #[test]
    fn ridisegna_il_riquadro_in_una_nuova_posizione() {
        let mut ops = vec![
            op("w", &[2.0]),
            op("re", &[10.0, 10.0, 100.0, 20.0]),
            op("S", &[]),
        ];
        assert_eq!(
            edit_ops(
                &mut ops,
                [10.0, 10.0, 110.0, 30.0],
                Action::Resize([50.0, 60.0, 200.0, 90.0])
            ),
            1
        );
        assert_eq!(names(&ops), ["w", "re", "S"]);
        let v: Vec<f64> = ops[1].operands.iter().filter_map(num).collect();
        assert_eq!(v, vec![50.0, 60.0, 150.0, 30.0]);
    }

    fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> Vec<Operation> {
        vec![op("m", &[x1, y1]), op("l", &[x2, y2]), op("S", &[])]
    }
    fn four(r: [f64; 4]) -> Vec<Operation> {
        let mut v = vec![op("w", &[0.5])];
        v.extend(line(r[0], r[3], r[2], r[3]));
        v.extend(line(r[0], r[1], r[2], r[1]));
        v.extend(line(r[0], r[1], r[0], r[3]));
        v.extend(line(r[2], r[1], r[2], r[3]));
        v
    }
    #[test]
    fn quattro_linee_diventano_un_rettangolo() {
        let r = [10.0, 10.0, 110.0, 30.0];
        let mut ops = four(r);
        assert_eq!(unify_line_borders(&mut ops, &[r]), 1);
        assert_eq!(names(&ops), ["w", "re", "S", "n", "n", "n"]);
        assert_eq!(ops[1].operands[2], Object::Real(100.0));
        assert_eq!(ops[1].operands[3], Object::Real(20.0));
    }
    #[test]
    fn tre_lati_non_bastano() {
        let r = [10.0, 10.0, 110.0, 30.0];
        let mut ops = four(r);
        ops.truncate(ops.len() - 3);
        let before = names(&ops).join(",");
        assert_eq!(unify_line_borders(&mut ops, &[r]), 0);
        assert_eq!(names(&ops).join(","), before);
    }
    #[test]
    fn un_lato_in_comune_tra_due_campi_non_si_tocca() {
        let a = [10.0, 10.0, 110.0, 30.0];
        let b = [110.0, 10.0, 210.0, 30.0];
        let mut ops = four(a);
        // il campo b non ha una linea sinistra propria: usa il lato destro di a
        ops.extend(line(b[0], b[3], b[2], b[3]));
        ops.extend(line(b[0], b[1], b[2], b[1]));
        ops.extend(line(b[2], b[1], b[2], b[3]));
        let n = ops.len();
        assert_eq!(unify_line_borders(&mut ops, &[a, b]), 0);
        assert_eq!(ops.len(), n);
    }
}
