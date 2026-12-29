use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=locales");

    // Use the same parser as i18n!, but emit data instead of tens of thousands
    // of map.insert calls in one function. The latter exhausts LLVM's memory.
    let locales = rust_i18n::try_load_locales("locales", |_| false, true)?;
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let mut table = BufWriter::new(File::create(out.join("catalogs.rs"))?);
    writeln!(table, "&[")?;
    for (locale, messages) in locales {
        writeln!(table, "({locale:?}, &[")?;
        for (key, value) in messages {
            writeln!(table, "({key:?}, {value:?}),")?;
        }
        writeln!(table, "]),")?;
    }
    writeln!(table, "]")?;
    table.flush()?;
    Ok(())
}
