use super::*;
use super::*;

#[test]
fn caches_stay_bounded_across_many_families_and_sizes() {
    let measurer = FontTextMeasurer::bundled().expect("bundled fonts");
    for i in 0..(MAX_METRICS_CACHE_ENTRIES + 64) {
        let fam = format!("MissingFamily{i}, sans-serif");
        let _ = measurer.font_metrics(&fam, 16.0, None);
        let _ = measurer.measure_text("x", &fam, 16.0);
    }
    for i in 0..(MAX_METRICS_ENTRIES_PER_FAMILY + 16) {
        let _ = measurer.font_metrics("sans-serif", 10.0 + i as f32, None);
    }

    let cache = measurer.cache.lock().expect("lock cache");
    assert!(cache.families.len() <= MAX_FAMILY_CACHE_ENTRIES);
    assert!(cache.metrics.len() <= MAX_METRICS_CACHE_ENTRIES);
    assert!(
        cache
            .metrics
            .values()
            .all(|bucket| bucket.len() <= MAX_METRICS_ENTRIES_PER_FAMILY)
    );
}

#[test]
fn advance_cache_distinguishes_font_families() {
    let regular = include_bytes!("../../../fonts/assets/DejaVuSans.ttf").to_vec();
    let bold = include_bytes!("../../../fonts/assets/DejaVuSans-Bold.ttf").to_vec();
    let mut db = FontDatabase::new();
    db.load_font_data_family("AliasReg", regular.clone())
        .expect("load AliasReg");
    db.load_font_data_family("AliasBold", bold.clone())
        .expect("load AliasBold");

    let mut control_db = FontDatabase::new();
    control_db
        .load_font_data_family("AliasBold", bold)
        .expect("load control AliasBold");
    let control = FontTextMeasurer::from_database(control_db);
    let control_bold = control.measure_text_styled("Hello", "AliasBold", 16.0, 400, false);

    let measurer = FontTextMeasurer::from_database(db);
    let reg_width = measurer.measure_text_styled("Hello", "AliasReg", 16.0, 400, false);
    let bold_width = measurer.measure_text_styled("Hello", "AliasBold", 16.0, 400, false);

    assert!(
        (reg_width - bold_width).abs() > 0.5,
        "different font families must yield different advances: reg={reg_width}, bold={bold_width}"
    );
    assert!(
        (bold_width - control_bold).abs() < 1e-4,
        "AliasBold width {bold_width} must match control {control_bold}"
    );
}
