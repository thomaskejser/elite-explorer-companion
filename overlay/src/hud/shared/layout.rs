use crate::hud::*;

pub(in crate::hud) struct Backdrop {
    pub(in crate::hud) pixels: Vec<(u32, f64, f64)>,
}

pub(in crate::hud) struct Layout {
    pub(in crate::hud) width: i32,
    pub(in crate::hud) height: i32,
    pub(in crate::hud) alpha: f64,
    pub(in crate::hud) nearest: Option<TableBox>,
    pub(in crate::hud) sector: Option<TableBox>,
    pub(in crate::hud) carrier_table: Option<TableBox>,
    pub(in crate::hud) plan_nearest: Option<TableBox>,
    pub(in crate::hud) tour: Option<TableBox>,
    pub(in crate::hud) jump: Option<RouteBox>,
    pub(in crate::hud) sheets: Vec<SheetBox>,
    pub(in crate::hud) popup: Option<PopupBox>,
    pub(in crate::hud) minimap: Option<MiniBox>,
    pub(in crate::hud) marks: Option<MarksBox>,
    pub(in crate::hud) system_list: Option<ListBox>,
}

impl Layout {
    pub(in crate::hud) fn sized(width: i32, height: i32) -> Layout {
        Layout {
            width,
            height,
            alpha: 1.0,
            nearest: None,
            sector: None,
            carrier_table: None,
            plan_nearest: None,
            tour: None,
            jump: None,
            sheets: Vec::new(),
            popup: None,
            minimap: None,
            marks: None,
            system_list: None,
        }
    }
}
