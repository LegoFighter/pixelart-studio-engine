//! The numbers of a trace are read as they were written: the pitch of a voice is compared to the last bit.

#[test]
fn a_traces_numbers_are_read_to_the_last_bit() {
    for text in ["222.29999999999998", "914.7142857142857", "385.70000000000005", "210.88468825718758", "890.402017085903", "0.1", "1e-7"] {
        let read: serde_json::Value = serde_json::from_str(text).expect("a number");
        let exact: f64 = text.parse().expect("a number");
        assert_eq!(read.as_f64().map(f64::to_bits), Some(exact.to_bits()), "{text} is read as {read}");
    }
}
