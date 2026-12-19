//! Thread-local clock + bounds context for Rhai template scripts.
//!
//! Frame pre-baking installs [`ClockGuard`] / [`BoundsGuard`] around each
//! node-frame evaluation so helper `fn`s can call `current_time()`,
//! `bounds("card")`, `self_bounds()`, etc. without threading parameters.
//! Outside baking (load-time `{{ }}` expansion) clock functions return zero
//! and bounds functions return `()`.

use std::cell::RefCell;
use std::rc::Rc;

use j2v_types::{BoundsLookup, ElementBounds, FrameClock};
use rhai::{Dynamic, Engine, ImmutableString, Map};

thread_local! {
    static CURRENT_CLOCK: RefCell<Option<FrameClock>> = const { RefCell::new(None) };
    static CURRENT_BOUNDS: RefCell<Option<Rc<dyn BoundsLookup>>> = const { RefCell::new(None) };
}

pub(crate) struct ClockGuard {
    prev: Option<FrameClock>,
}

impl ClockGuard {
    pub(crate) fn set(clock: FrameClock) -> Self {
        let prev = CURRENT_CLOCK.with(|cell| cell.borrow_mut().replace(clock));
        Self { prev }
    }
}

impl Drop for ClockGuard {
    fn drop(&mut self) {
        CURRENT_CLOCK.with(|cell| {
            *cell.borrow_mut() = self.prev;
        });
    }
}

pub(crate) struct BoundsGuard {
    prev: Option<Rc<dyn BoundsLookup>>,
}

impl BoundsGuard {
    pub(crate) fn set(bounds: Option<Rc<dyn BoundsLookup>>) -> Self {
        let prev = CURRENT_BOUNDS.with(|cell| {
            let mut cell = cell.borrow_mut();
            std::mem::replace(&mut *cell, bounds)
        });
        Self { prev }
    }
}

impl Drop for BoundsGuard {
    fn drop(&mut self) {
        CURRENT_BOUNDS.with(|cell| {
            *cell.borrow_mut() = self.prev.take();
        });
    }
}

fn current_clock() -> Option<FrameClock> {
    CURRENT_CLOCK.with(|cell| *cell.borrow())
}

fn current_bounds() -> Option<Rc<dyn BoundsLookup>> {
    CURRENT_BOUNDS.with(|cell| cell.borrow().clone())
}

fn bounds_to_dynamic(b: ElementBounds) -> Dynamic {
    let mut map = Map::new();
    map.insert("x".into(), Dynamic::from(b.x));
    map.insert("y".into(), Dynamic::from(b.y));
    map.insert("left".into(), Dynamic::from(b.x));
    map.insert("top".into(), Dynamic::from(b.y));
    map.insert("right".into(), Dynamic::from(b.right()));
    map.insert("bottom".into(), Dynamic::from(b.bottom()));
    map.insert("width".into(), Dynamic::from(b.width));
    map.insert("height".into(), Dynamic::from(b.height));
    map.insert("cx".into(), Dynamic::from(b.cx()));
    map.insert("cy".into(), Dynamic::from(b.cy()));
    map.insert("local_x".into(), Dynamic::from(b.local_x));
    map.insert("local_y".into(), Dynamic::from(b.local_y));
    Dynamic::from_map(map)
}

fn lookup_bounds(selector: &str, visual: bool) -> Dynamic {
    let Some(bounds) = current_bounds() else {
        return Dynamic::UNIT;
    };
    match bounds.get_bounds(selector, visual) {
        Some(b) => bounds_to_dynamic(b),
        None => Dynamic::UNIT,
    }
}

fn bounds_fn(selector: ImmutableString) -> Dynamic {
    lookup_bounds(selector.as_str(), false)
}

fn visual_bounds_fn(selector: ImmutableString) -> Dynamic {
    lookup_bounds(selector.as_str(), true)
}

fn self_bounds_fn() -> Dynamic {
    let Some(bounds) = current_bounds() else {
        return Dynamic::UNIT;
    };
    match bounds.self_bounds() {
        Some(b) => bounds_to_dynamic(b),
        None => Dynamic::UNIT,
    }
}

fn parent_bounds_fn() -> Dynamic {
    let Some(bounds) = current_bounds() else {
        return Dynamic::UNIT;
    };
    match bounds.parent_bounds() {
        Some(b) => bounds_to_dynamic(b),
        None => Dynamic::UNIT,
    }
}

fn bounds_or_fn(selector: ImmutableString, fallback: Dynamic) -> Dynamic {
    let v = bounds_fn(selector);
    if v.is_unit() {
        fallback
    } else {
        v
    }
}

fn clock_map() -> Map {
    let c = current_clock().unwrap_or_default();
    let mut map = Map::new();
    map.insert("time".into(), Dynamic::from(c.time));
    map.insert("frame".into(), Dynamic::from(c.frame));
    map.insert("node_time".into(), Dynamic::from(c.time));
    map.insert("node_frame".into(), Dynamic::from(c.frame));
    map.insert("dt".into(), Dynamic::from(c.dt));
    map.insert("progress".into(), Dynamic::from(c.progress));
    map.insert("duration".into(), Dynamic::from(c.duration));
    map.insert("scene_time".into(), Dynamic::from(c.scene_time));
    map.insert("scene_frame".into(), Dynamic::from(c.scene_frame));
    map.insert("scene_duration".into(), Dynamic::from(c.scene_duration));
    map.insert("global_time".into(), Dynamic::from(c.global_time));
    map.insert("global_frame".into(), Dynamic::from(c.global_frame));
    map.insert("total_duration".into(), Dynamic::from(c.total_duration));
    map.insert("total_frames".into(), Dynamic::from(c.total_frames));
    map.insert("fps".into(), Dynamic::from(c.fps));
    map
}

pub(crate) fn register_runtime_fns(engine: &mut Engine) {
    // Clock (default = global video time/frame; zero outside baking).
    engine.register_fn("current_time", || current_clock().map(|c| c.global_time).unwrap_or(0.0));
    engine.register_fn("current_frame", || current_clock().map(|c| c.global_frame).unwrap_or(0));
    engine.register_fn("node_time", || current_clock().map(|c| c.time).unwrap_or(0.0));
    engine.register_fn("node_frame", || current_clock().map(|c| c.frame).unwrap_or(0));
    engine.register_fn("scene_time", || current_clock().map(|c| c.scene_time).unwrap_or(0.0));
    engine.register_fn("scene_frame", || current_clock().map(|c| c.scene_frame).unwrap_or(0));
    engine.register_fn("scene_duration", || current_clock().map(|c| c.scene_duration).unwrap_or(0.0));
    engine.register_fn("global_time", || current_clock().map(|c| c.global_time).unwrap_or(0.0));
    engine.register_fn("global_frame", || current_clock().map(|c| c.global_frame).unwrap_or(0));
    engine.register_fn("total_duration", || current_clock().map(|c| c.total_duration).unwrap_or(0.0));
    engine.register_fn("total_frames", || current_clock().map(|c| c.total_frames).unwrap_or(0));
    engine.register_fn("progress", || current_clock().map(|c| c.progress).unwrap_or(0.0));
    engine.register_fn("duration", || current_clock().map(|c| c.duration).unwrap_or(0.0));
    engine.register_fn("fps", || current_clock().map(|c| c.fps).unwrap_or(0.0));
    engine.register_fn("dt", || current_clock().map(|c| c.dt).unwrap_or(0.0));
    engine.register_fn("clock", clock_map);

    // Element bounds (returns a map, or () when missing / inactive / no layout).
    engine.register_fn("bounds", bounds_fn);
    engine.register_fn("visual_bounds", visual_bounds_fn);
    engine.register_fn("self_bounds", self_bounds_fn);
    engine.register_fn("parent_bounds", parent_bounds_fn);
    engine.register_fn("bounds_or", bounds_or_fn);
}
