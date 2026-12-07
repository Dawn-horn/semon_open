use calamine::{Data, Reader, Xlsx, open_workbook};

fn main() {
    let path = "config/生灵.xlsx";
    let mut wb: Xlsx<_> = open_workbook(path).expect("无法打开生灵.xlsx");

    for sheet_name in wb.sheet_names().to_vec() {
        println!("=== Sheet: {} ===", sheet_name);
        if let Ok(range) = wb.worksheet_range(&sheet_name) {
            for (i, row) in range.rows().enumerate() {
                let cells: Vec<String> = row.iter().map(|c| match c {
                    Data::Empty => String::new(),
                    Data::String(s) => s.clone(),
                    Data::Float(f) => {
                        if f.fract() == 0.0 { format!("{}", *f as i64) }
                        else { format!("{}", f) }
                    }
                    Data::Int(n) => n.to_string(),
                    Data::Bool(b) => b.to_string(),
                    other => format!("{:?}", other),
                }).collect();
                println!("{:3}: {}", i, cells.join(" | "));
            }
        }
        println!();
    }
}
