//! Re-exportación y delegación al crate desacoplado `iq_files`.

pub use iq_files::{
    export_iq_file, export_iq_to_memory, read_iq_file, read_iq_from_memory,
    read_iq_memory, write_iq_file, write_iq_memory, IqExportFormat, IqFormat,
};
