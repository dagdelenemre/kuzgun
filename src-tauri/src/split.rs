//! Bölünmüş görünüm: aynı çalışma alanında 2–4 sekmenin aynı anda görünmesi.

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::RECT;

pub const MAX_PANES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Yan yana
    #[default]
    Columns,
    /// Üst üste
    Rows,
    /// 3 bölme: solda bir, sağda iki; 4 bölme: 2x2
    Grid,
}

impl Layout {
    pub fn parse(s: &str) -> Layout {
        match s {
            "rows" => Layout::Rows,
            "grid" => Layout::Grid,
            _ => Layout::Columns,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    pub tabs: Vec<u64>,
    pub layout: Layout,
}

fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

/// `n` eşit parçaya böler (aralarında `gap` boşluk); son parça yuvarlama artığını alır.
fn cuts(start: i32, len: i32, n: i32, gap: i32) -> Vec<(i32, i32)> {
    let size = ((len - gap * (n - 1)) / n).max(1);
    (0..n)
        .map(|i| {
            let a = start + i * (size + gap);
            let b = if i == n - 1 { start + len } else { a + size };
            (a, b)
        })
        .collect()
}

/// Bölmelerin konumları (içerik penceresine göre fiziksel piksel).
pub fn rects(ids: &[u64], layout: Layout, area: RECT, gap: i32) -> Vec<(u64, RECT)> {
    let n = ids.len() as i32;
    if n <= 1 {
        return ids.iter().map(|id| (*id, area)).collect();
    }
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let cols = |ids: &[u64], top: i32, bottom: i32, left: i32, width: i32| -> Vec<(u64, RECT)> {
        cuts(left, width, ids.len() as i32, gap)
            .into_iter()
            .zip(ids)
            .map(|((a, b), id)| (*id, rect(a, top, b, bottom)))
            .collect()
    };
    let rows = |ids: &[u64], left: i32, right: i32, top: i32, height: i32| -> Vec<(u64, RECT)> {
        cuts(top, height, ids.len() as i32, gap)
            .into_iter()
            .zip(ids)
            .map(|((a, b), id)| (*id, rect(left, a, right, b)))
            .collect()
    };
    match (layout, n) {
        (Layout::Rows, _) => rows(ids, area.left, area.right, area.top, h),
        (Layout::Columns, _) | (Layout::Grid, 2) => cols(ids, area.top, area.bottom, area.left, w),
        (Layout::Grid, 3) => {
            let halves = cuts(area.left, w, 2, gap);
            let mut out = vec![(ids[0], rect(halves[0].0, area.top, halves[0].1, area.bottom))];
            out.extend(rows(&ids[1..], halves[1].0, halves[1].1, area.top, h));
            out
        }
        (Layout::Grid, _) => {
            let hs = cuts(area.top, h, 2, gap);
            let mut out = cols(&ids[..2], hs[0].0, hs[0].1, area.left, w);
            out.extend(cols(&ids[2..4.min(ids.len())], hs[1].0, hs[1].1, area.left, w));
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> RECT {
        rect(0, 0, 1000, 600)
    }

    #[test]
    fn single_fills_area() {
        let r = rects(&[1], Layout::Columns, area(), 6);
        assert_eq!(r[0].1, area());
    }

    #[test]
    fn columns_split_width_with_gap() {
        let r = rects(&[1, 2], Layout::Columns, area(), 6);
        assert_eq!(r[0].1, rect(0, 0, 497, 600));
        assert_eq!(r[1].1, rect(503, 0, 1000, 600));
    }

    #[test]
    fn grid_three_and_four() {
        let r3 = rects(&[1, 2, 3], Layout::Grid, area(), 6);
        assert_eq!(r3[0].1.bottom, 600, "sol bölme tam yükseklik");
        assert_eq!(r3[1].1.left, r3[2].1.left, "sağdakiler aynı sütunda");
        assert!(r3[1].1.bottom < r3[2].1.top);
        let r4 = rects(&[1, 2, 3, 4], Layout::Grid, area(), 6);
        assert_eq!(r4.len(), 4);
        assert_eq!(r4[3].1, rect(503, 303, 1000, 600));
    }

    #[test]
    fn rows_cover_height() {
        let r = rects(&[1, 2, 3], Layout::Rows, area(), 6);
        assert_eq!(r.last().unwrap().1.bottom, 600);
        assert_eq!(r[0].1.top, 0);
    }
}
