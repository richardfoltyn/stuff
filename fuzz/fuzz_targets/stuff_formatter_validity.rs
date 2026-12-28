#![no_main]

use libfuzzer_sys::{Corpus, fuzz_target};

fuzz_target!(|case: &[u8]| -> Corpus {
    let Ok(source) = std::str::from_utf8(case) else {
        return Corpus::Reject;
    };
    for options in stuff_fuzz::FORMAT_OPTIONS.iter() {
        let _ = stuff_fuzz::formatter_validity(source, options);
    }
    Corpus::Keep
});
