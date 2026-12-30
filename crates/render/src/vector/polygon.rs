//! Validate the same unwrapped, projected edges used by the rasterizer.
use super::{Pos, Result, V, array, line};

pub(super) fn parse(coords: &V) -> Result<Vec<Vec<Pos>>> {
    let rows = array(coords)?;
    if rows.is_empty() {
        return Err("polygon needs an exterior ring".into());
    }
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            let vertices = array(row)?;
            let ring = line(row).map_err(|err| format!("ring {i}: {err}"))?;
            // Compare all ordinates, including altitude, before reducing to XY.
            let first = array(&vertices[0])?;
            let last = array(&vertices[vertices.len() - 1])?;
            if vertices.len() < 4
                || first.len() != last.len()
                || first
                    .iter()
                    .zip(last)
                    .any(|(a, b)| a.as_f64() != b.as_f64())
            {
                return Err(format!(
                    "ring {i} must close with the same position and have at least four positions"
                ));
            }
            Ok(ring)
        })
        .collect()
}

fn side(a: Pos, b: Pos, p: Pos) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

// Called after checking intersections, so the sample cannot be on the boundary.
fn contains(ring: &[Pos], p: Pos) -> bool {
    let mut inside = false;
    for edge in ring.windows(2) {
        let (a, b) = (edge[0], edge[1]);
        if (a.1 > p.1) != (b.1 > p.1) && (side(a, b, p) > 0.) == (b.1 > a.1) {
            inside = !inside;
        }
    }
    inside
}

struct Edge {
    ring: usize,
    index: usize,
    a: Pos,
    b: Pos,
}
impl Edge {
    fn left(&self) -> f64 {
        self.a.0.min(self.b.0)
    }
    fn right(&self) -> f64 {
        self.a.0.max(self.b.0)
    }
    fn intersects(&self, other: &Self) -> bool {
        let (a, b, c, d) = (self.a, self.b, other.a, other.b);
        // The horizontal intervals overlap by construction.
        if a.1.min(b.1) > c.1.max(d.1) || c.1.min(d.1) > a.1.max(b.1) {
            return false;
        }
        let separated = |u: f64, v: f64| (u > 0. && v > 0.) || (u < 0. && v < 0.);
        !separated(side(a, b, c), side(a, b, d)) && !separated(side(c, d, a), side(c, d, b))
    }
}

pub(super) fn validate(rings: &[Vec<Pos>]) -> Result<()> {
    let mut edges = Vec::new();
    for (i, ring) in rings.iter().enumerate() {
        if ring.len() < 4 || ring.first() != ring.last() {
            return Err(format!("ring {i} collapses or winds around the world"));
        }
        let n = ring.len() - 1;
        let mut area = 0.;
        for j in 0..n {
            let (a, b, c) = (ring[j], ring[j + 1], ring[(j + 2) % n]);
            // Adjacent edges may meet at a vertex but must not double back.
            if side(a, b, c) == 0. && (a.0 - b.0) * (c.0 - b.0) + (a.1 - b.1) * (c.1 - b.1) > 0. {
                return Err(format!("ring {i} has overlapping edges"));
            }
            area += side(ring[0], a, b);
            edges.push(Edge {
                ring: i,
                index: j,
                a,
                b,
            });
        }
        if area == 0. {
            return Err(format!("ring {i} has zero area"));
        }
    }
    // Sweep by left bound. Only compare edges whose x ranges overlap.
    edges.sort_unstable_by(|a, b| a.left().total_cmp(&b.left()));
    for (i, a) in edges.iter().enumerate() {
        for b in &edges[i + 1..] {
            if b.left() > a.right() {
                break;
            }
            if a.ring == b.ring {
                let d = a.index.abs_diff(b.index);
                if d == 1 || d == rings[a.ring].len() - 2 {
                    continue;
                }
            }
            if a.intersects(b) {
                return Err(format!("ring {} meets or crosses ring {}", a.ring, b.ring));
            }
        }
    }
    // With disjoint boundaries one vertex determines containment.
    for (i, hole) in rings.iter().enumerate().skip(1) {
        if !contains(&rings[0], hole[0]) {
            return Err(format!("hole {i} is outside the exterior"));
        }
        for other in &rings[1..i] {
            if contains(hole, other[0]) || contains(other, hole[0]) {
                return Err(format!("hole {i} overlaps another hole"));
            }
        }
    }
    Ok(())
}
