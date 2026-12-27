#![no_main]

use libfuzzer_sys::{Corpus, fuzz_target};

fuzz_target!(|case: &[u8]| -> Corpus {
    let Ok(source) = std::str::from_utf8(case) else {
        return Corpus::Reject;
    };
    stuff_fuzz::parse_simple(source);
    Corpus::Keep
});
