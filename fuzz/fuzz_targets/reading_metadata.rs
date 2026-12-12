#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    complyph_reader_fuzz::metadata::reading_metadata(data);
});
