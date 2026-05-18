use calamine::{Reader, open_workbook, Xlsx, DataType};

fn main() {
    let path = "config/生灵.xlsx";
    let mut wb: Xlsx<_> = open_workbook(path).expect("无法打开生灵.xlsx");

    for sheet_name in wb.sheet_names().to_vec() {
        println!("=== Sheet: {} ===", sheet_name);
        if let Some(Ok(range)) = wb.worksheet_range(&sheet_name) {
            for (i, row) in range.rows().enumerate() {
                let cells: Vec<String> = row.iter().map(|c| match c {
                    DataType::Empty => String::new(),
                    DataType::String(s) => s.clone(),
                    DataType::Float(f) => {
                        if f.fract() == 0.0 { format!("{}", *f as i64) }
                        else { format!("{}", f) }
                    }
                    DataType::Int(n) => n.to_string(),
                    DataType::Bool(b) => b.to_string(),
                    other => format!("{:?}", other),
                }).collect();
                println!("{:3}: {}", i, cells.join(" | "));
            }
        }
        println!();
    }
}
