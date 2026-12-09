use std::path::Path;

use rust_xlsxwriter::{
    Chart, ChartLegendPosition, ChartLine, ChartSeries, ChartSolidFill, ChartType, ExcelDateTime,
    Format, Table, TableColumn, Workbook, Worksheet, XlsxError,
};
use serde::Deserialize;

use crate::models::{DailyStats, ModelStats};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Labels {
    charts: String,
    daily: String,
    models: String,
    titles: [String; 4],
    no_performance: String,
    daily_headers: [String; 14],
    model_headers: [String; 9],
}

fn finish_table(sheet: &mut Worksheet, headers: &[String], last_row: u32) -> Result<(), XlsxError> {
    if last_row > 0 {
        let columns: Vec<_> = headers
            .iter()
            .map(|s| TableColumn::new().set_header(s))
            .collect();
        sheet.add_table(
            0,
            0,
            last_row,
            columns.len() as u16 - 1,
            &Table::new().set_columns(&columns),
        )?;
    } else {
        sheet.write_row(0, 0, headers.iter().map(String::as_str))?;
    }
    sheet
        .set_autofit_max_width(480)
        .autofit()
        .set_freeze_panes(1, 1)?;
    Ok(())
}

fn chart(kind: ChartType, title: &str) -> Chart {
    let mut chart = Chart::new(kind);
    chart.title().set_name(title);
    chart.legend().set_position(ChartLegendPosition::Bottom);
    chart.set_width(560).set_height(310);
    chart
}

fn series<'a>(chart: &'a mut Chart, sheet: &str, col: u16, end: u32) -> &'a mut ChartSeries {
    chart
        .add_series()
        .set_name((sheet, 0, col))
        .set_categories((sheet, 1, 0, end, 0))
        .set_values((sheet, 1, col, end, col))
}

fn build_workbook(
    daily: &[DailyStats],
    models: &[ModelStats],
    labels: &Labels,
) -> Result<Workbook, XlsxError> {
    let mut book = Workbook::new();
    let dashboard = book.add_worksheet().set_name(&labels.charts)?;
    dashboard.set_screen_gridlines(false);
    let end = daily.len() as u32;
    let mut usage = chart(ChartType::ColumnStacked, &labels.titles[0]);
    let daily_sheet = labels.daily.as_str();
    for (col, color) in [
        (1, "38BDF8"),
        (2, "34D399"),
        (3, "F59E0B"),
        (4, "A78BFA"),
        (5, "F472B6"),
    ] {
        series(&mut usage, daily_sheet, col, end)
            .set_format(ChartSolidFill::new().set_color(color));
    }
    usage.x_axis().set_num_format("yyyy-mm-dd");
    dashboard.insert_chart(1, 1, &usage)?;

    let mut hit = chart(ChartType::Area, &labels.titles[1]);
    series(&mut hit, daily_sheet, 8, end).set_format(ChartSolidFill::new().set_color("34D399"));
    hit.x_axis().set_num_format("yyyy-mm-dd");
    hit.y_axis().set_min(0).set_max(1).set_num_format("0%");
    hit.legend().set_hidden();
    dashboard.insert_chart(1, 10, &hit)?;

    if daily
        .iter()
        .any(|d| d.tps_sample_count > 0 || d.ttft_sample_count > 0)
    {
        let mut perf = chart(ChartType::Line, &labels.titles[2]);
        series(&mut perf, daily_sheet, 9, end).set_format(ChartLine::new().set_color("38BDF8"));
        series(&mut perf, daily_sheet, 10, end)
            .set_secondary_axis(true)
            .set_format(ChartLine::new().set_color("F59E0B"));
        perf.x_axis().set_num_format("yyyy-mm-dd");
        perf.y_axis().set_name("tok/s");
        perf.y2_axis().set_name("ms");
        dashboard.insert_chart(18, 1, &perf)?;
    } else {
        dashboard.write_string(18, 1, &labels.no_performance)?;
    }
    if !models.is_empty() {
        let mut share = chart(ChartType::Bar, &labels.titles[3]);
        series(&mut share, &labels.models, 1, models.len().min(8) as u32)
            .set_format(ChartSolidFill::new().set_color("38BDF8"));
        share.x_axis().set_min(0).set_max(1).set_num_format("0%");
        share.y_axis().set_reverse();
        share.legend().set_hidden();
        dashboard.insert_chart(18, 10, &share)?;
    }

    let percent = Format::new().set_num_format("0.0%");
    let date = Format::new().set_num_format("yyyy-mm-dd");
    let count = Format::new().set_num_format("#,##0");
    let decimal = Format::new().set_num_format("#,##0.0");
    let sheet = book.add_worksheet().set_name(daily_sheet)?;
    for (index, d) in daily.iter().enumerate() {
        let row = index as u32 + 1;
        sheet.write_with_format(row, 0, ExcelDateTime::parse_from_str(&d.date)?, &date)?;
        sheet.write_row_with_format(
            row,
            1,
            [
                d.uncached_input,
                d.cache_read,
                d.cache_write,
                d.output,
                d.reasoning,
                d.total_tokens,
                d.total_prompt_tokens,
            ],
            &count,
        )?;
        sheet.write_with_format(row, 8, d.cache_hit_rate / 100.0, &percent)?;
        sheet.write_row_with_format(
            row,
            9,
            [d.avg_tps, d.median_ttft_ms, d.avg_ttft_ms],
            &decimal,
        )?;
        sheet.write_row_with_format(row, 12, [d.tps_sample_count, d.ttft_sample_count], &count)?;
    }
    finish_table(sheet, &labels.daily_headers, end)?;
    sheet.set_column_width(0, 16)?;

    let sheet = book.add_worksheet().set_name(&labels.models)?;
    for (index, m) in models.iter().enumerate() {
        let row = index as u32 + 1;
        sheet.write_string(row, 0, &m.model_key)?;
        sheet.write_with_format(row, 1, m.share_percent / 100.0, &percent)?;
        sheet.write_row_with_format(
            row,
            2,
            [m.processed_tokens, m.total_tokens, m.request_count],
            &count,
        )?;
        sheet.write_with_format(row, 5, m.cache_hit_rate / 100.0, &percent)?;
        sheet.write_row_with_format(
            row,
            6,
            [m.avg_tps, m.median_ttft_ms, m.avg_ttft_ms],
            &decimal,
        )?;
    }
    finish_table(sheet, &labels.model_headers, models.len() as u32)?;
    Ok(book)
}

fn save_workbook(path: &Path, mut book: Workbook) -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing save directory")?)?;
    book.save_to_writer(temp.as_file())?;
    match path.extension() {
        None => temp.persist_noclobber(path.with_extension("xlsx")),
        Some(ext) if ext.eq_ignore_ascii_case("xlsx") => temp.persist(path),
        Some(_) => return Err("Use the .xlsx extension".into()),
    }
    .map_err(|e| e.error)?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn export_excel(
    window: tauri::Window,
    daily: Vec<DailyStats>,
    models: Vec<ModelStats>,
    labels: Labels,
) -> Result<bool, String> {
    let first = daily.first().ok_or("No daily data")?;
    let last = daily.last().ok_or("No daily data")?;
    let name = format!("TokenTray_{}_{}.xlsx", first.date, last.date);
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .add_filter("Excel (.xlsx)", &["xlsx"])
        .set_file_name(name)
        .save_file()
        .await
    else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let book = build_workbook(&daily, &models, &labels).map_err(|e| e.to_string())?;
        save_workbook(file.path(), book).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implied_extension_never_replaces_an_unconfirmed_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("report.xlsx");
        std::fs::write(&target, b"existing").unwrap();
        let result = save_workbook(&dir.path().join("report"), Workbook::new());
        assert!(result.is_err());
        assert_eq!(std::fs::read(target).unwrap(), b"existing");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
