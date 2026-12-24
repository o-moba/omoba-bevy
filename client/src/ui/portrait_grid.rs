//! Balance a wrapped portrait list in catalogue order. Flex growth absorbs
//! rounding remainders at both integer and fractional display scales.
use bevy::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PortraitGrid {
    width: f32,
    gap: f32,
    pub rows: usize,
    short: usize,
    extra: usize,
}

impl PortraitGrid {
    pub fn new(width: f32, gap: f32, min: f32, count: usize, limit: usize) -> Self {
        let capacity = (((width + gap) / (min + gap)).floor() as usize)
            .min(limit)
            .max(1);
        let rows = count.div_ceil(capacity);
        Self {
            width,
            gap,
            rows,
            short: count / rows.max(1),
            extra: count % rows.max(1),
        }
    }

    pub fn before_row(self, row: usize) -> usize {
        row.min(self.rows) * self.short + row.min(self.extra)
    }

    pub fn columns_at(self, index: usize) -> usize {
        self.short + usize::from(index < self.before_row(self.extra))
    }

    pub fn basis(self, index: usize) -> f32 {
        let n = self.columns_at(index).max(1) as f32;
        // Keep the basis just below the line-break threshold. The free
        // fraction is redistributed within each row by the flex layout.
        ((self.width - (n - 1.) * self.gap) / n - 0.1).max(1.)
    }

    pub fn fit(self, node: &mut Node, index: usize, height: f32) {
        node.width = Val::Px(self.basis(index));
        node.min_width = Val::ZERO;
        node.height = Val::Px(height);
        node.flex_grow = 1.;
        node.flex_shrink = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn balanced_portraits_preserve_every_entry_and_fill_last_rows() {
        for (n, limit, rows) in [
            (0, 4, vec![]),
            (3, 4, vec![3]),
            (8, 4, vec![4, 4]),
            (17, 4, vec![4, 4, 3, 3, 3]),
            (17, 6, vec![6, 6, 5]),
        ] {
            let plan =
                PortraitGrid::new(1232. / 3., 8., if limit == 4 { 92. } else { 44. }, n, limit);
            let mut i = 0;
            for (row, count) in rows.iter().enumerate() {
                assert_eq!(plan.before_row(row), i);
                for _ in 0..*count {
                    assert_eq!(plan.columns_at(i), *count);
                    i += 1;
                }
            }
            assert_eq!(i, n);
            assert_eq!(plan.rows, rows.len());
        }
    }
}
