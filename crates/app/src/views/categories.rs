//! 支出分類（PLAN §4 收支 4）：圓環圖＋表格，點分類下鑽看子分類。
//!
//! 第一層（依分類）在 `Derived` 裡已經算好；子分類要等使用者點了才算，
//! 結果快取在 `State` 裡，換分類、資料更新、跨過午夜才重算。

use std::f32::consts::TAU;

use amo_core::cashflow::{CategoryStat, category_breakdown};
use chrono::{DateTime, NaiveDate, Utc};
use eframe::egui::{self, Color32, Mesh, Pos2, Sense, Shape, Vec2};

use crate::derived::Loaded;
use crate::format::{self, Money};
use crate::layout::Breakpoint;
use crate::theme::space;
use crate::views::widgets::{
    self, HEADER_HEIGHT, ROW_HEIGHT, UiExt, framed_table, header_cell, number_cell, number_column,
};
use egui_extras::Column;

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

// ── 狀態與快取 ─────────────────────────────────────────────

#[derive(Debug, Default)]
pub struct State {
    /// 目前下鑽的分類，例如 `"食"`；`None` = 全部分類。
    ///
    /// 存 `String`（擁有）而不是 `&str`（借用 `Loaded` 裡的名稱）：State 是 `AmoApp` 的欄位，
    /// 如果它借用 `Loaded`，`AmoApp` 就得帶生命週期參數，而且 `Loaded` 和它在同一個 struct 裡
    /// → 又是 P3a 的自我參照。點一下複製一個幾個字的名稱，是最簡單也正確的做法。
    drill: Option<String>,
    cache: Option<SubCache>,
}

/// 子分類的計算結果，以及它是用什麼條件算出來的。
#[derive(Debug)]
struct SubCache {
    category: String,
    fetched_at: DateTime<Utc>,
    today: NaiveDate,
    stats: Vec<CategoryStat>,
}

impl SubCache {
    /// 條件都一樣才能沿用。用借用來比，每一幀檢查時不需要複製任何字串。
    fn matches(&self, category: &str, fetched_at: DateTime<Utc>, today: NaiveDate) -> bool {
        self.category == category && self.fetched_at == fetched_at && self.today == today
    }
}

impl State {
    /// 目前要顯示的那一層：全部分類，或某個分類底下的子分類。
    ///
    /// 回傳的切片可能借自 `loaded`（第一層），也可能借自 `self`（子分類快取），
    /// 所以兩個參數和回傳值用同一個生命週期 `'a` 綁在一起。
    fn current<'a>(&'a mut self, loaded: &'a Loaded) -> &'a [CategoryStat] {
        let Some(category) = &self.drill else {
            return &loaded.derived.categories;
        };
        let (fetched_at, today) = (loaded.fetched_at, loaded.derived.today);
        // is_some_and：有快取「而且」條件相同 → 可以沿用
        let fresh = self
            .cache
            .as_ref()
            .is_some_and(|cache| cache.matches(category, fetched_at, today));
        if !fresh {
            self.cache = None;
        }
        // get_or_insert_with：是 None 才呼叫閉包算一份放進去，然後借出裡面的值
        let cache = self.cache.get_or_insert_with(|| SubCache {
            stats: category_breakdown(&loaded.data.portfolio.transactions, today, Some(category)),
            // 只有真的要重算時才複製分類名稱
            category: category.clone(),
            fetched_at,
            today,
        });
        &cache.stats
    }
}

// ── 圓環圖的切塊與幾何（純函式，可以測） ─────────────────────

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

// ── 畫面 ───────────────────────────────────────────────────

pub fn show(ui: &mut egui::Ui, loaded: &Loaded, state: &mut State, money: Money, bp: Breakpoint) {
    // 先決定要不要返回／下鑽，最後才改 state：畫面這一幀借用 state 時不能同時改它
    let mut action: Option<Action> = None;

    ui.horizontal(|ui| match &state.drill {
        None => ui.section_header("支出分類", "近 12 個完整月的生活支出"),
        Some(category) => {
            if ui.button("← 全部分類").clicked() {
                action = Some(Action::Back);
            }
            ui.section_header(&format!("{category} 的子分類"), "近 12 個完整月");
        }
    });
    ui.add_space(space::SM);

    let drilled = state.drill.is_some();
    let stats = state.current(loaded);
    if stats.is_empty() {
        ui.note("沒有資料");
    } else if bp.is_compact() {
        // 窄視窗：圓環在上（置中）、表格在下
        ui.vertical_centered(|ui| {
            if let Some(clicked) = donut(ui, stats, drilled, money) {
                action = Some(Action::Drill(clicked));
            }
        });
        ui.add_space(space::MD);
        if let Some(clicked) = table(ui, stats, drilled, money) {
            action = Some(Action::Drill(clicked));
        }
    } else {
        ui.horizontal_top(|ui| {
            if let Some(clicked) = donut(ui, stats, drilled, money) {
                action = Some(Action::Drill(clicked));
            }
            ui.add_space(space::XL);
            ui.vertical(|ui| {
                if let Some(clicked) = table(ui, stats, drilled, money) {
                    action = Some(Action::Drill(clicked));
                }
            });
        });
    }

    match action {
        Some(Action::Back) => state.drill = None,
        Some(Action::Drill(name)) => state.drill = Some(name),
        None => {}
    }
}

enum Action {
    Back,
    Drill(String),
}

/// 畫圓環圖；點了某一塊（而且可以下鑽）就回傳它的名稱。
fn donut(ui: &mut egui::Ui, stats: &[CategoryStat], drilled: bool, money: Money) -> Option<String> {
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

/// 分類表。第一層的分類名稱可以點；點了回傳名稱。
fn table(ui: &mut egui::Ui, stats: &[CategoryStat], drilled: bool, money: Money) -> Option<String> {
    let mut clicked = None;
    // 表格上色要和圓環圖一致：同一個分類用同一個顏色
    let colored: Vec<&str> = slices(stats).iter().map(|s| s.name).collect();

    // 表格放在圓環圖右邊，framed_table 撐滿剩下的寬度，就會貼齊卡片右緣
    framed_table(ui, |ui| {
        widgets::table(ui)
            .id_salt("categories")
            // 分類欄吃掉剩下的寬度，數字欄靠右
            .column(Column::remainder().at_least(120.0))
            .columns(number_column(90.0), 3)
            .header(HEADER_HEIGHT, |mut header| {
                header.col(|ui| header_cell(ui, "分類", false));
                for title in ["占比", "月均", "比前 12 月"] {
                    header.col(|ui| header_cell(ui, title, true));
                }
            })
            .body(|mut body| {
                for stat in stats {
                    let color = colored
                        .iter()
                        .position(|name| *name == stat.name)
                        .map_or(PALETTE[MAX_SLICES - 1], |i| PALETTE[i]);
                    body.row(ROW_HEIGHT, |mut tr| {
                        tr.col(|ui| {
                            // 色塊：和圓環圖同一個顏色
                            let (swatch, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().rect_filled(swatch, 3.0, color);
                            let name = display_name(&stat.name);
                            if drilled {
                                ui.label(name);
                            } else if ui.link(name).clicked() {
                                clicked = Some(stat.name.clone());
                            }
                        });
                        tr.col(|ui| number_cell(ui, format::percent(stat.share)));
                        tr.col(|ui| number_cell(ui, money.amount(stat.monthly_avg)));
                        // 支出變化不是漲跌，不用紅綠
                        tr.col(|ui| {
                            number_cell(
                                ui,
                                stat.change.map_or("—".to_owned(), format::signed_percent),
                            );
                        });
                    });
                }
            });
    });
    if !drilled {
        ui.add_space(space::SM);
        ui.note("點分類名稱或圓環看子分類；前 12 月不足 12 個月時顯示「—」");
    }
    clicked
}

/// 子分類可能是空字串
fn display_name(name: &str) -> &str {
    if name.is_empty() {
        "（未分類）"
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_core::model::{Portfolio, Summary, Transaction, TxKind};
    use amo_sheets::SheetData;
    use std::collections::BTreeMap;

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

    // ── 下鑽與快取 ──

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("合法日期")
    }

    fn tx(category: &str, subcategory: &str, amount: f64) -> Transaction {
        Transaction {
            date: date(2026, 11, 3),
            amount,
            kind: TxKind::Living,
            category: category.to_owned(),
            subcategory: subcategory.to_owned(),
        }
    }

    fn loaded(fetched_at: DateTime<Utc>) -> Loaded {
        let portfolio = Portfolio {
            summary: Summary {
                total_assets: 0.0,
                stock_value: 0.0,
                total_gain: 0.0,
                gain_rate: 0.0,
                cash_total: 0.0,
                physical_assets: 0.0,
                receivables: 0.0,
                extra: BTreeMap::new(),
            },
            allocations: vec![],
            holdings: vec![],
            asset_history: vec![],
            transactions: vec![
                tx("食", "早餐", 100.0),
                tx("食", "午餐", 300.0),
                tx("行", "捷運", 50.0),
            ],
        };
        let data = SheetData {
            portfolio,
            skipped_foreign_expenses: 0,
        };
        Loaded::new(fetched_at, data, false, date(2026, 12, 8))
    }

    fn names(stats: &[CategoryStat]) -> Vec<&str> {
        stats.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn top_level_then_drill_down() {
        let loaded = loaded(DateTime::<Utc>::MIN_UTC);
        let mut state = State::default();
        assert_eq!(names(state.current(&loaded)), ["食", "行"]);

        state.drill = Some("食".to_owned());
        assert_eq!(names(state.current(&loaded)), ["午餐", "早餐"]);
    }

    #[test]
    fn cache_is_reused_then_invalidated() {
        let first = loaded(DateTime::<Utc>::MIN_UTC);
        let mut state = State {
            drill: Some("食".to_owned()),
            cache: None,
        };
        state.current(&first);
        let cached_at = state.cache.as_ref().map(|c| c.fetched_at);
        assert_eq!(cached_at, Some(DateTime::<Utc>::MIN_UTC));

        // 換了一個分類 → 重算
        state.drill = Some("行".to_owned());
        assert_eq!(names(state.current(&first)), ["捷運"]);

        // 資料重新整理（抓取時間不同）→ 重算
        let refreshed = loaded(DateTime::<Utc>::MAX_UTC);
        state.current(&refreshed);
        let cached_at = state.cache.as_ref().map(|c| c.fetched_at);
        assert_eq!(cached_at, Some(DateTime::<Utc>::MAX_UTC));
    }

    #[test]
    fn empty_subcategory_has_a_display_name() {
        assert_eq!(display_name(""), "（未分類）");
        assert_eq!(display_name("早餐"), "早餐");
    }
}
