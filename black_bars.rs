#[derive(Default)]
#[repr(C)]
pub struct Detector {
    active: usize,
    pending: usize,
    since: i64,
    last: i64,
    width: usize,
    height: usize,
}

impl Detector {
    pub fn update(
        &mut self, width: usize, height: usize, now: i64,
        dark: impl Fn(usize, usize) -> bool,
    ) -> usize {
        if width != self.width || height != self.height ||
            now < self.last || now.saturating_sub(self.last) > 2_000_000 {
            *self = Self::default();
            self.width = width;
            self.height = height;
        } else if now.saturating_sub(self.last) < 80_000 {
            return self.active;
        }
        self.last = now;
        // A fade to black provides no evidence that the picture boundaries moved.
        let lit = (1..=5).flat_map(|y| (1..=5).map(move |x| (x, y)))
            .filter(|&(x, y)| !dark(width * x / 6, height * y / 6)).count();
        if lit < 4 {
            self.pending = self.active;
            self.since = now;
            return self.active;
        }
        let measure = |along: usize, depth: usize, vertical: bool| {
            let bright_samples = |position| {
                (1..=32).filter(|&sample| {
                    let point = along * sample / 33;
                    if vertical { !dark(position, point) } else { !dark(point, position) }
                }).count()
            };
            let limit = depth / 4;
            let a = (0..limit).take_while(|&p| bright_samples(p) <= 2).count();
            let b = (0..limit).take_while(|&p| bright_samples(depth - 1 - p) <= 2).count();
            let size = a.min(b) & !1;
            if size >= 4 && a.max(b) < limit && a.abs_diff(b) <= 4 &&
                bright_samples(a) >= 8 && bright_samples(depth - 1 - b) >= 8 {
                size
            } else {
                0
            }
        };
        let horizontal = measure(width, height, false);
        let vertical = measure(height, width, true);
        // Use one axis and pack its direction into the low bit.
        let candidate = match (horizontal, vertical) {
            (size, 0) => size,
            (0, size) => size | 1,
            _ => self.active,
        };
        if candidate != self.pending {
            self.pending = candidate;
            self.since = now;
        } else if now.saturating_sub(self.since) >= 500_000 {
            self.active = candidate;
        }
        self.active
    }
}
