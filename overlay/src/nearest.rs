use crate::row::*;

pub const GROUPS: [&str; 5] = ["Carriers", "Material Trader", "Points of Interest", "Stars", "Tech Brokers"];

fn group(row: &Row) -> Option<&'static str> {
    let detail = row.detail.as_deref().unwrap_or_default();
    match row.grp() {
        ROW_CARRIER => Some(GROUPS[0]),
        ROW_SERVICE if detail.ends_with("mat. trader") => Some(GROUPS[1]),
        ROW_POI => Some(GROUPS[2]),
        ROW_CONFIRMED | ROW_NEUTRON => Some(GROUPS[3]),
        ROW_SERVICE if detail.ends_with("tech broker") => Some(GROUPS[4]),
        _ => None,
    }
}

pub fn carriers(rows: &[Row]) -> Vec<[f64; 3]> {
    let mut at: Vec<[f64; 3]> = Vec::new();
    for pos in rows.iter().filter(|r| group(r) == Some(GROUPS[0])).filter_map(Row::xyz) {
        if !at.contains(&pos) {
            at.push(pos);
        }
    }
    at
}

pub fn spelled_out(row: Row) -> Row {
    match group(&row) {
        Some(name) if name == GROUPS[1] || name == GROUPS[4] => row,
        _ => Row { type_label: row.detail.clone(), ..row },
    }
}

fn header(name: &str) -> Row {
    Row { type_label: Some(name.into()), row_grp: Some(ROW_HEADER), ..Row::default() }
}

pub fn grouped(rows: Vec<Row>) -> Vec<Row> {
    let (mut out, rest): (Vec<Row>, Vec<Row>) = rows.into_iter().partition(|r| group(r).is_none());
    for name in GROUPS {
        let mut members = rest.iter().filter(|r| group(r) == Some(name)).cloned().peekable();
        if members.peek().is_some() {
            out.push(header(name));
            out.extend(members);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_maps_mark_each_place_a_nearest_carrier_is_once() {
        let at = |grp, detail, x| Row { x: Some(x), y: Some(0.0), z: Some(0.0), ..row(grp, "", detail) };
        let rows = [
            at(ROW_CARRIER, "UC on a carrier", 1.0),
            at(ROW_CARRIER, "Vista on a carrier", 1.0),
            at(ROW_CARRIER, "Vista on a carrier", 2.0),
            at(ROW_SERVICE, "Universal Cartographics", 3.0),
            row(ROW_CARRIER, "", "nowhere"),
        ];
        assert_eq!(carriers(&rows), [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]);
    }

    fn row(grp: i64, label: &str, detail: &str) -> Row {
        Row { system: Some("X".into()), type_label: Some(label.into()), detail: Some(detail.into()), row_grp: Some(grp), ..Row::default() }
    }

    fn labels(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.type_label.as_deref().unwrap()).collect()
    }

    #[test]
    fn rows_without_a_group_lead_and_each_group_keeps_its_order_under_its_header() {
        let sirius = crate::sirius::nearest([0.0; 3]).unwrap();
        let rows = grouped(vec![
            row(ROW_NEUTRON, "NEUTRON", ""),
            sirius,
            row(ROW_CARRIER, "UC CARR", "UC on a carrier"),
            row(ROW_SERVICE, "UC", "Universal Cartographics"),
            row(ROW_POI, "Anomaly", "K08-Type Anomaly"),
            row(ROW_CARRIER, "VISTA CARR", "Vista on a carrier"),
            row(ROW_SERVICE, "Raw", "Raw mat. trader"),
            row(ROW_CONFIRMED, "BLK HOLE", ""),
            row(ROW_GGG, "GGG", ""),
            row(ROW_SERVICE, "Human", "Human tech broker"),
            row(ROW_ROUTE, "COLONIA", "Colonia"),
        ]);
        assert_eq!(
            labels(&rows),
            ["UC", "GGG", "COLONIA", "Carriers", "UC CARR", "VISTA CARR", "Material Trader", "Raw", "Points of Interest", "Anomaly", "Stars", "NEUTRON", "BLK HOLE", "Tech Brokers", "Sirius", "Human"]
        );
        assert!(rows.iter().all(|r| r.selectable() != GROUPS.contains(&r.type_label.as_deref().unwrap())));
    }

    #[test]
    fn the_galaxy_map_spells_out_a_service_unless_its_subheader_already_does() {
        let label = |r| spelled_out(r).type_label.unwrap();
        assert_eq!(label(row(ROW_SERVICE, "VISTA", "Vista Genomics")), "Vista Genomics");
        assert_eq!(label(row(ROW_CARRIER, "UC CARR", "UC on a carrier")), "UC on a carrier");
        assert_eq!(label(row(ROW_SERVICE, "Raw", "Raw mat. trader")), "Raw");
        assert_eq!(label(row(ROW_POI, "Anomaly", "K08-Type Anomaly")), "K08-Type Anomaly");
        assert_eq!(label(row(ROW_SERVICE, "Guardian", "Guardian tech broker")), "Guardian");
    }

    #[test]
    fn a_group_with_no_rows_has_no_header() {
        assert_eq!(labels(&grouped(vec![row(ROW_NEUTRON, "NEUTRON", "")])), ["Stars", "NEUTRON"]);
        assert!(grouped(Vec::new()).is_empty());
    }
}
