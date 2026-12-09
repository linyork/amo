//! RWD（P9b）：依寬度決定版面。這裡只有純函式，不碰 egui，可以直接單元測試。

/// 版面的三個等級。
///
/// `PartialOrd, Ord`：derive 出來的大小順序就是**變體宣告的順序**，
/// 所以 `Compact < Medium < Wide`，可以直接寫 `bp >= Breakpoint::Medium`。
/// 換順序宣告的話比較結果也會跟著變，所以這三個的先後順序是有意義的。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    /// 內容區 < 720：側欄收成上方一列、表格藏欄位、圓環和表格上下排
    Compact,
    /// 720 ～ 1100：一般筆電視窗
    Medium,
    /// ≥ 1100：全螢幕、大螢幕；內容最寬 1200 置中
    Wide,
}

impl Breakpoint {
    const MEDIUM_MIN: f32 = 720.0;
    const WIDE_MIN: f32 = 1100.0;

    /// 依「內容區的寬度」決定等級。
    pub fn from_width(width: f32) -> Self {
        if width < Self::MEDIUM_MIN {
            Breakpoint::Compact
        } else if width < Self::WIDE_MIN {
            Breakpoint::Medium
        } else {
            Breakpoint::Wide
        }
    }

    /// 依視窗寬度決定等級：先扣掉側欄的寬度，才是內容區的寬度。
    ///
    /// 不能直接量「畫出來的內容區有多寬」：Compact 時側欄收起來，內容區變寬，
    /// 下一幀就會判斷成 Medium、側欄又出現……每一幀來回跳。
    /// 一律假設側欄存在來算，結果只跟視窗寬度有關，就不會跳。
    pub fn for_window(window_width: f32, sidebar_width: f32) -> Self {
        Self::from_width(window_width - sidebar_width)
    }

    /// 窄視窗：側欄收成上方一列、部分區塊改成上下排。
    pub fn is_compact(self) -> bool {
        self == Breakpoint::Compact
    }
}

/// 內容區最寬多少；再寬就置中，大螢幕上不會拉得太散。
pub const CONTENT_MAX_WIDTH: f32 = 1200.0;

/// 一張 KPI 卡片（含間距）至少要多寬
const KPI_MIN_WIDTH: f32 = 180.0;

/// `count` 張 KPI 卡片在 `width` 寬的地方，一排放幾張。
///
/// 先算一排最多放得下幾張，再把卡片平均分到各排：
/// 5 張、一排最多 4 張 → 要 2 排 → 每排 3 張（3＋2），而不是 4＋1 剩一張孤零零的。
pub fn kpi_columns(count: usize, width: f32) -> usize {
    if count == 0 {
        return 1;
    }
    // `as usize`：f32 → usize 會無條件捨去，負數變 0；max(1) 確保至少一張
    let fit = ((width / KPI_MIN_WIDTH) as usize).max(1);
    if fit >= count {
        return count;
    }
    let rows = count.div_ceil(fit);
    count.div_ceil(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints_split_at_720_and_1100() {
        assert_eq!(Breakpoint::from_width(719.0), Breakpoint::Compact);
        assert_eq!(Breakpoint::from_width(720.0), Breakpoint::Medium);
        assert_eq!(Breakpoint::from_width(1099.0), Breakpoint::Medium);
        assert_eq!(Breakpoint::from_width(1100.0), Breakpoint::Wide);
    }

    #[test]
    fn breakpoints_are_ordered() {
        assert!(Breakpoint::Compact < Breakpoint::Medium);
        assert!(Breakpoint::Wide >= Breakpoint::Medium);
    }

    #[test]
    fn window_width_excludes_sidebar() {
        // 預設視窗 1200 寬、側欄 196 → 內容區 1004，是 Medium
        assert_eq!(Breakpoint::for_window(1200.0, 196.0), Breakpoint::Medium);
        assert_eq!(Breakpoint::for_window(900.0, 196.0), Breakpoint::Compact);
    }

    #[test]
    fn kpis_fit_in_one_row_when_wide() {
        // 總覽 5 張、收支 4 張
        assert_eq!(kpi_columns(5, 1000.0), 5);
        assert_eq!(kpi_columns(4, 1000.0), 4);
    }

    #[test]
    fn kpis_balance_rows_instead_of_leaving_one_alone() {
        // 一排最多 4 張：5 張排成 3＋2，不是 4＋1
        assert_eq!(kpi_columns(5, 800.0), 3);
        // 一排最多 3 張：4 張排成 2＋2，不是 3＋1
        assert_eq!(kpi_columns(4, 600.0), 2);
        // 一排最多 2 張：5 張排成 2＋2＋1（沒辦法更平均）
        assert_eq!(kpi_columns(5, 400.0), 2);
    }

    #[test]
    fn kpis_at_least_one_column() {
        assert_eq!(kpi_columns(5, 100.0), 1);
        assert_eq!(kpi_columns(5, -10.0), 1);
        assert_eq!(kpi_columns(0, 800.0), 1);
    }
}
