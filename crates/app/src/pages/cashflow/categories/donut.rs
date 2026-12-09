//! 支出分類的圓環圖：切塊（前 7 大＋其他）、角度、滑鼠命中、用三角形畫出環形。
//!
//! 幾何計算（[`slices`]、[`slice_angles`]、[`hit_test`]）是純函式，不需要 egui 畫面就能測。

use std::f32::consts::TAU;

use amo_core::cashflow::CategoryStat;
use eframe::egui::{self, Color32, Mesh, Pos2, Sense, Shape, Vec2};

use super::display_name;
use crate::ui::format::{self, Money};

/// 圓環圖最多幾塊：前 7 大＋「其他」
const MAX_SLICES: usize = 8;
const OTHERS: &str = "其他";
/// 圓環圖的外半徑、內半徑（像素）
const OUTER: f32 = 100.0;
const INNER: f32 = 60.0;
/// 滑鼠移上去時那一塊往外凸多少
const HOVER_GROW: f32 = 8.0;

/// 分類色：不用紅綠（漲跌專用），也避開警示用的橘黃。最後一個灰色給「其他」。
const PALETTE: [Color32; MAX_SLICES] = [
    Color32::from_rgb(78, 140, 230),
    Color32::from_rgb(160, 120, 220),
    Color32::from_rgb(214, 182, 72),
    Color32::from_rgb(110, 196, 236),
    Color32::from_rgb(176, 134, 96),
    Color32::from_rgb(196, 176, 240),
    Color32::from_rgb(122, 142, 172),
    Color32::from_rgb(150, 150, 150),
];

/// 圓環圖的一塊。
#[derive(Debug, Clone, PartialEq)]
struct Slice<'a> {
    name: &'a str,
    value: f64,
    /// 點了可以下鑽（「其他」是合併出來的，不能點）
    drillable: bool,
}

/// 前 7 大各自一塊，其餘合併成「其他」。合計 ≤ 0 的分類（退款比支出多）不畫。
/// `stats` 已經依金額由大到小排好。
fn slices(stats: &[CategoryStat]) -> Vec<Slice<'_>> {
    let positive: Vec<&CategoryStat> = stats.iter().filter(|s| s.recent_total > 0.0).collect();
    if positive.len() <= MAX_SLICES {
        return positive
            .iter()
            .map(|s| Slice {
                name: &s.name,
                value: s.recent_total,
                drillable: true,
            })
            .collect();
    }
    let (top, rest) = positive.split_at(MAX_SLICES - 1);
    let mut out: Vec<Slice<'_>> = top
        .iter()
        .map(|s| Slice {
            name: &s.name,
            value: s.recent_total,
            drillable: true,
        })
        .collect();
    out.push(Slice {
        name: OTHERS,
        value: rest.iter().map(|s| s.recent_total).sum(),
        drillable: false,
    });
    out
}

/// 從 12 點鐘方向開始
const START: f32 = -TAU / 4.0;

/// 每一塊的（起始角度, 結束角度），弧度、順時針（螢幕的 y 軸朝下，角度變大就是順時針）。
fn slice_angles(values: &[f64]) -> Vec<(f32, f32)> {
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let mut start = START;
    values
        .iter()
        .map(|v| {
            let span = (v / total) as f32 * TAU;
            let range = (start, start + span);
            start += span;
            range
        })
        .collect()
}

/// 滑鼠位置落在哪一塊。不在環上（太靠中心或太外面）就是 `None`。
fn hit_test(center: Pos2, pointer: Pos2, angles: &[(f32, f32)], outer: f32) -> Option<usize> {
    let d = pointer - center;
    let r = d.length();
    if !(INNER..=outer).contains(&r) {
        return None;
    }
    // atan2 回傳 -π～π；把它轉到 [START, START + TAU) 這一圈，才能和切塊的角度比
    let mut angle = d.y.atan2(d.x);
    while angle < START {
        angle += TAU;
    }
    angles
        .iter()
        .position(|&(from, to)| (from..to).contains(&angle))
}

/// 用三角形拼出一塊環形扇區：沿著角度走，每一步在內、外圈各放一個點，相鄰兩步連成兩個三角形。
fn ring_segment(mesh: &mut Mesh, center: Pos2, (from, to): (f32, f32), outer: f32, color: Color32) {
    // 每 1/96 圈一步，小塊至少 2 步
    let steps = ((to - from) / TAU * 96.0).ceil().max(2.0) as u32;
    // Mesh 的頂點編號是 u32；這一塊從目前頂點數接著編
    let base = mesh.vertices.len() as u32;
    for i in 0..=steps {
        let angle = from + (to - from) * i as f32 / steps as f32;
        let dir = Vec2::angled(angle);
        mesh.colored_vertex(center + dir * outer, color);
        mesh.colored_vertex(center + dir * INNER, color);
    }
    for i in 0..steps {
        let (o0, i0, o1, i1) = (
            base + 2 * i,
            base + 2 * i + 1,
            base + 2 * i + 2,
            base + 2 * i + 3,
        );
        mesh.add_triangle(o0, i0, o1);
        mesh.add_triangle(i0, i1, o1);
    }
}

/// 畫圓環圖；點了某一塊（而且可以下鑽）就回傳它的名稱。
pub(super) fn show(
    ui: &mut egui::Ui,
    stats: &[CategoryStat],
    drilled: bool,
    money: Money,
) -> Option<String> {
    let size = Vec2::splat((OUTER + HOVER_GROW) * 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let center = rect.center();
    let slices = slices(stats);
    let values: Vec<f64> = slices.iter().map(|s| s.value).collect();
    let angles = slice_angles(&values);
    let hovered = response
        .hover_pos()
        .and_then(|pos| hit_test(center, pos, &angles, OUTER + HOVER_GROW));

    let mut mesh = Mesh::default();
    for (i, range) in angles.iter().enumerate() {
        let outer = if hovered == Some(i) {
            OUTER + HOVER_GROW
        } else {
            OUTER
        };
        ring_segment(&mut mesh, center, *range, outer, PALETTE[i]);
    }
    ui.painter().add(Shape::mesh(mesh));

    let hovered_slice = hovered.and_then(|i| slices.get(i));
    // 子分類那一層不能再往下鑽
    let clicked = hovered_slice
        .filter(|s| s.drillable && !drilled && response.clicked())
        .map(|s| s.name.to_owned());
    if let Some(slice) = hovered_slice {
        let total: f64 = values.iter().sum();
        response.on_hover_text(format!(
            "{}\n{}（{}）",
            display_name(slice.name),
            money.amount(slice.value),
            format::percent(slice.value / total)
        ));
    }
    clicked
}

/// 表格色塊要和圓環同色：回傳「分類名稱 → 顏色」的查詢函式。
///
/// 回傳 `impl Fn(&str) -> Color32 + '_`：閉包裡留著借自 `stats` 的名稱，
/// 所以它活不過 `stats`（`'_` 就是在說這件事）。
pub(super) fn color_lookup(stats: &[CategoryStat]) -> impl Fn(&str) -> Color32 + '_ {
    let colored: Vec<&str> = slices(stats).iter().map(|s| s.name).collect();
    move |name| {
        colored
            .iter()
            .position(|colored| *colored == name)
            .map_or(PALETTE[MAX_SLICES - 1], |i| PALETTE[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(name: &str, recent_total: f64) -> CategoryStat {
        CategoryStat {
            name: name.to_owned(),
            recent_total,
            share: 0.0,
            monthly_avg: 0.0,
            change: None,
        }
    }

    #[test]
    fn few_categories_are_all_drillable() {
        let stats = [stat("食", 300.0), stat("行", 100.0)];
        let s = slices(&stats);
        assert_eq!(s.len(), 2);
        assert!(s.iter().all(|s| s.drillable));
    }

    #[test]
    fn more_than_eight_merges_into_others() {
        let names = ["食", "行", "住", "衣", "育", "樂", "醫", "雜", "禮", "稅"];
        let stats: Vec<CategoryStat> = names
            .iter()
            .enumerate()
            .map(|(i, n)| stat(n, 1_000.0 - i as f64 * 10.0))
            .collect();
        let s = slices(&stats);
        assert_eq!(s.len(), MAX_SLICES);
        let others = s.last().expect("有其他");
        assert_eq!(others.name, OTHERS);
        assert!(!others.drillable);
        // 雜、禮、稅 = 930 + 920 + 910
        assert_eq!(others.value, 2_760.0);
    }

    #[test]
    fn negative_totals_are_not_drawn() {
        let stats = [stat("食", 300.0), stat("退款多的分類", -50.0)];
        assert_eq!(slices(&stats).len(), 1);
    }

    #[test]
    fn angles_cover_full_circle_from_twelve_oclock() {
        let angles = slice_angles(&[3.0, 1.0]);
        assert_eq!(angles.len(), 2);
        assert_eq!(angles[0].0, START);
        assert!((angles[0].1 - (START + TAU * 0.75)).abs() < 1e-6);
        assert!((angles[1].1 - (START + TAU)).abs() < 1e-6);
        assert!(slice_angles(&[0.0]).is_empty());
    }

    #[test]
    fn hit_test_finds_slice_under_pointer() {
        let center = Pos2::new(0.0, 0.0);
        // 第一塊占右半邊（12 點 → 6 點，順時針），第二塊占左半邊
        let angles = slice_angles(&[1.0, 1.0]);
        let r = (INNER + OUTER) / 2.0;
        // 3 點鐘方向（右邊）
        assert_eq!(hit_test(center, Pos2::new(r, 0.0), &angles, OUTER), Some(0));
        // 9 點鐘方向（左邊）
        assert_eq!(
            hit_test(center, Pos2::new(-r, 0.0), &angles, OUTER),
            Some(1)
        );
        // 正上方偏左一點點：atan2 給的是負角度，要轉一圈才對得上第二塊的結尾
        assert_eq!(
            hit_test(center, Pos2::new(-1.0, -r), &angles, OUTER),
            Some(1)
        );
        // 圓心（甜甜圈的洞）、外面
        assert_eq!(hit_test(center, center, &angles, OUTER), None);
        assert_eq!(
            hit_test(center, Pos2::new(OUTER + 1.0, 0.0), &angles, OUTER),
            None
        );
    }

    #[test]
    fn ring_segment_builds_triangles() {
        let mut mesh = Mesh::default();
        ring_segment(
            &mut mesh,
            Pos2::ZERO,
            (0.0, TAU / 4.0),
            OUTER,
            Color32::WHITE,
        );
        // 1/4 圈 = 24 步 → 25 對頂點、48 個三角形
        assert_eq!(mesh.vertices.len(), 50);
        assert_eq!(mesh.indices.len(), 48 * 3);
    }
}
