//! Placement and hit testing for the overlay and action menu, in one screen coordinate space.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }

    /// Moves a box of the given size so it lies inside `self`.
    fn fit(&self, x: f64, y: f64, w: f64, h: f64) -> Point {
        Point { x: x.min(self.x + self.w - w).max(self.x), y: y.min(self.y + self.h - h).max(self.y) }
    }
}

pub fn overlay_origin(area: Rect, w: f64, h: f64, top: bool, margin: f64) -> Point {
    let y = if top { area.y + margin } else { area.y + area.h - h - margin };
    area.fit(area.x + (area.w - w) / 2.0, y, w, h)
}

/// Beside the pointer: to its right, or to its left when there is no room.
pub fn menu_origin(area: Rect, cursor: Point, w: f64, h: f64, centered: bool, gap: f64) -> Point {
    let y = cursor.y - h / 2.0;
    let x = if centered {
        cursor.x - w / 2.0
    } else if cursor.x + gap + w <= area.x + area.w {
        cursor.x + gap
    } else {
        cursor.x - gap - w
    };
    area.fit(x, y, w, h)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Outside,
    Center,
    Item(usize),
}

/// Which slice is under the pointer. Slice 0 is centred on 12 o'clock; order is clockwise.
pub fn radial_hit(menu: Rect, p: Point, count: usize) -> Hit {
    let outer = menu.w.min(menu.h) / 2.0;
    let (dx, dy) = (p.x - menu.x - menu.w / 2.0, p.y - menu.y - menu.h / 2.0);
    let distance = dx.hypot(dy);
    if distance > outer || count == 0 {
        return Hit::Outside;
    }
    if distance < outer * INNER_RATIO {
        return Hit::Center;
    }
    let slice = std::f64::consts::TAU / count as f64;
    let angle = (dx.atan2(-dy) + slice / 2.0).rem_euclid(std::f64::consts::TAU);
    Hit::Item(((angle / slice) as usize).min(count - 1))
}

/// Shared with the menu drawing in `src/menu.tsx`.
pub const INNER_RATIO: f64 = 0.34;

pub fn linear_hit(menu: Rect, p: Point, count: usize) -> Hit {
    if !menu.contains(p) || count == 0 {
        return Hit::Outside;
    }
    Hit::Item((((p.y - menu.y) / menu.h * count as f64) as usize).min(count - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: -1920.0, y: 25.0, w: 1920.0, h: 1055.0 };

    #[test]
    fn menu_stays_on_its_monitor_everywhere() {
        for x in (-1920..0).step_by(37) {
            for y in (25..1080).step_by(31) {
                for centered in [true, false] {
                    let cursor = Point { x: x as f64, y: y as f64 };
                    let o = menu_origin(AREA, cursor, 208.0, 208.0, centered, 14.0);
                    assert!(o.x >= AREA.x && o.x + 208.0 <= AREA.x + AREA.w);
                    assert!(o.y >= AREA.y && o.y + 208.0 <= AREA.y + AREA.h);
                    if !centered {
                        let menu = Rect { x: o.x, y: o.y, w: 208.0, h: 208.0 };
                        assert_eq!(radial_hit(menu, cursor, 4), Hit::Outside);
                    }
                }
            }
        }
    }

    #[test]
    fn slices_are_clockwise_from_the_top() {
        let m = Rect { x: 0.0, y: 0.0, w: 200.0, h: 200.0 };
        let at = |x, y| radial_hit(m, Point { x, y }, 4);
        assert_eq!(at(100.0, 20.0), Hit::Item(0));
        assert_eq!(at(180.0, 100.0), Hit::Item(1));
        assert_eq!(at(100.0, 180.0), Hit::Item(2));
        assert_eq!(at(20.0, 100.0), Hit::Item(3));
        assert_eq!(at(95.0, 20.0), Hit::Item(0));
        assert_eq!(at(100.0, 100.0), Hit::Center);
        assert_eq!(at(2.0, 2.0), Hit::Outside);
    }

    #[test]
    fn overlay_is_centred_above_the_bottom_edge() {
        let o = overlay_origin(AREA, 560.0, 100.0, false, 24.0);
        assert_eq!(o, Point { x: -1240.0, y: 956.0 });
        let narrow = Rect { x: 0.0, y: 0.0, w: 300.0, h: 80.0 };
        assert_eq!(overlay_origin(narrow, 560.0, 100.0, false, 24.0), Point { x: 0.0, y: 0.0 });
    }

    #[test]
    fn linear_rows() {
        let m = Rect { x: 0.0, y: 0.0, w: 100.0, h: 200.0 };
        assert_eq!(linear_hit(m, Point { x: 5.0, y: 199.0 }, 4), Hit::Item(3));
        assert_eq!(linear_hit(m, Point { x: 101.0, y: 5.0 }, 4), Hit::Outside);
    }
}
