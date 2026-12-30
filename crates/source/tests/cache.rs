use eonloci_core::View;

#[test]
fn releasing_a_pinned_tile_allows_another_visible_tile_to_recover() {
    let mut c = cache();
    load(&mut c, 0, 10);
    c.update(&[tile(0), tile(1)], 512, 256);
    let r = c.next_request(0).unwrap();
    assert_eq!(c.complete(r.token, Ok(6), 0), Completion::OverBudget);
    c.update(&[tile(0), tile(1)], 512, 256);
    assert!(c.next_request(1).is_none());
    load(&mut c, 1, 6);
    assert_eq!(
        (c.stats().ready, c.stats().failed, c.stats().bytes),
        (1, 0, 6)
    );
}
use eonloci_source::{Completion, Limits, Sample, Tile, TileCache, tiles};

fn tile(x: u32) -> Tile {
    Tile {
        z: 3,
        x,
        y: 0,
        left: x as f64 * 256.,
        top: 0.,
        size: 256.,
    }
}
fn cache() -> TileCache {
    TileCache::new(Limits {
        entries: 2,
        bytes: 10,
        concurrent: 2,
        retries: 2,
    })
    .unwrap()
}
fn load(c: &mut TileCache, x: u32, size: u64) -> u64 {
    c.update(&[tile(x)], 256, 256);
    let r = c.next_request(0).unwrap();
    assert!(matches!(
        c.complete(r.token, Ok(size), 0),
        Completion::Cached(_)
    ));
    r.token
}
#[test]
fn repeated_world_and_shared_consumers() {
    let mut c = TileCache::default();
    let grid = tiles(View::new(0., 0., 1.), 1536, 512);
    assert_eq!(grid.len(), 12);
    c.update(&grid, 1536, 512);
    let mut tasks = vec![];
    while let Some(r) = c.next_request(0) {
        tasks.push(r);
    }
    assert_eq!(tasks.len(), 4);
    assert!(c.update(&grid[0..6], 1536, 512).len() == 2);
    assert_eq!(c.stats().active, 2);
    assert!(c.update(&grid[0..2], 512, 256).is_empty());
    assert_eq!(c.update(&[], 0, 0).len(), 2);
    assert_eq!(c.stats().active + c.stats().queued, 0);
    assert_eq!(c.stats().cancelled, 4);
}
#[test]
fn stale_pan_and_source_returns_cannot_overwrite_newer_tile() {
    let mut c = cache();
    c.update(&[tile(0)], 256, 256);
    let old = c.next_request(0).unwrap();
    assert_eq!(c.update(&[tile(1)], 256, 256), [old.token]);
    let b = c.next_request(0).unwrap();
    let latest = load(&mut c, 0, 5);
    assert_eq!(c.complete(old.token, Ok(4), 30), Completion::Stale);
    assert_eq!(c.complete(b.token, Err(None), 40), Completion::Stale);
    assert_eq!(c.sample(tile(0).id()).unwrap().token, latest);
    c.update(&[tile(2)], 256, 256);
    let r = c.next_request(0).unwrap();
    c.clear();
    assert_eq!(c.stats().bytes, 0);
    let new = load(&mut c, 2, 6);
    assert_ne!(new, r.token);
    assert_eq!(c.complete(r.token, Ok(9), 50), Completion::Stale);
    assert_eq!(c.stats().bytes, 6);
}
#[test]
fn retries_are_delayed_bounded_and_manual_refresh_recovers() {
    let mut c = cache();
    c.update(&[tile(0)], 256, 256);
    let r = c.next_request(10).unwrap();
    assert_eq!(
        c.complete(r.token, Err(Some(800)), 10),
        Completion::Retrying
    );
    assert_eq!(c.wake_at(), Some(810));
    assert!(c.next_request(809).is_none());
    let r = c.next_request(810).unwrap();
    assert_eq!(r.attempt, 1);
    assert_eq!(c.complete(r.token, Err(Some(0)), 810), Completion::Retrying);
    assert!(c.next_request(1209).is_none());
    let r = c.next_request(1210).unwrap();
    assert_eq!(c.complete(r.token, Err(Some(0)), 1210), Completion::Failed);
    assert!(c.next_request(99999).is_none());
    assert_eq!(
        (c.stats().failed, c.stats().retries, c.stats().queued),
        (1, 2, 0)
    );
    c.clear();
    load(&mut c, 0, 2);
    assert_eq!(c.stats().ready, 1);
}
#[test]
fn lru_budget_pin_and_oversize() {
    let mut c = cache();
    let a = load(&mut c, 0, 4);
    let b = load(&mut c, 1, 4);
    c.update(&[tile(0)], 256, 256);
    assert!(c.next_request(0).is_none());
    c.update(&[tile(2)], 256, 256);
    let t = c.next_request(0).unwrap();
    assert_eq!(c.complete(t.token, Ok(6), 0), Completion::Cached(vec![b]));
    assert_eq!(c.stats().bytes, 10);
    assert_eq!(c.sample(tile(0).id()).unwrap().token, a);
    c.update(&[tile(2), tile(0), tile(3)], 256, 256);
    let r = c.next_request(0).unwrap();
    assert_eq!(c.complete(r.token, Ok(4), 0), Completion::OverBudget);
    assert!(c.next_request(0).is_none());
    c.update(&[tile(4)], 256, 256);
    let r = c.next_request(0).unwrap();
    assert_eq!(c.complete(r.token, Ok(11), 0), Completion::OverBudget);
    assert_eq!(
        (c.stats().ready, c.stats().bytes, c.stats().evicted),
        (2, 10, 1)
    );
}
#[test]
fn cached_ancestor_is_cropped_until_child_arrives() {
    let mut c = cache();
    let token = load(&mut c, 1, 4);
    let child = Tile {
        z: 4,
        x: 3,
        y: 1,
        ..tile(1)
    };
    c.update(&[child], 256, 256);
    assert_eq!(
        c.sample(child.id()),
        Some(Sample {
            token,
            u: 0.5,
            v: 0.5,
            size: 0.5
        })
    );
    let r = c.next_request(0).unwrap();
    c.complete(r.token, Ok(4), 0);
    assert_eq!(c.sample(child.id()).unwrap().token, r.token);
}
#[test]
fn center_first_concurrency_and_hard_failure() {
    let mut c = cache();
    c.update(&[tile(0), tile(1), tile(2)], 768, 256);
    let middle = c.next_request(0).unwrap();
    assert_eq!(middle.id, tile(1).id());
    assert!(c.next_request(0).is_some());
    assert!(c.next_request(0).is_none());
    assert_eq!(c.stats().queued, 1);
    assert_eq!(c.complete(middle.token, Err(None), 0), Completion::Failed);
    assert_eq!(c.next_request(0).unwrap().id, tile(2).id());
    assert_eq!(c.stats().queued, 0);
}
#[test]
fn exact_edges_and_negative_columns() {
    let v = View::new(-135., 0., 2.);
    let one = tiles(View::new(-135., 40.97989806962013, 2.), 256, 256);
    assert_eq!(one.len(), 1);
    let visible = tiles(v, 1024, 512);
    assert_eq!(
        visible.iter().map(|t| t.x).take(5).collect::<Vec<_>>(),
        vec![2, 3, 0, 1, 2]
    );
    assert!(visible.iter().all(|t| t.y < 4));
}
