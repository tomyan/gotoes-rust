//! The quotes' payloads and keys, which the Go harness writes the same.

use super::{QuoteReceived, batch, primer, quote};

#[test]
fn given_a_quote_number_then_its_json_is_the_text_the_go_harness_appends() {
    let json = serde_json::to_string(&QuoteReceived::numbered(4)).expect("encodes");
    assert_eq!(
        json,
        r#"{"quote_id":"quote-4","carrier":"swift","service":"next-day","price_pence":1148,"currency":"GBP","collection_postcode":"LS1 4AP","delivery_postcode":"M1 1AE"}"#
    );
}

#[test]
fn given_numbers_in_turn_then_the_carriers_and_prices_go_round() {
    let carriers: Vec<_> = (0..4).map(|n| QuoteReceived::numbered(n).carrier).collect();
    assert_eq!(carriers, ["acme", "swift", "parcelco", "acme"]);
    let prices: Vec<_> = [0, 1, 135, 5_001]
        .into_iter()
        .map(|n| QuoteReceived::numbered(n).price_pence)
        .collect();
    // 135 * 37 = 4995; 5001 is 1 again once taken modulo 5000.
    assert_eq!(prices, [1_000, 1_037, 5_995, 1_037]);
}

#[test]
fn given_a_number_then_the_quote_and_the_primer_name_their_deliveries() {
    let measured = quote(12);
    assert_eq!(
        (
            measured.aggregate_type.as_str(),
            measured.aggregate_id.as_str(),
            measured.namespace.as_deref(),
            measured.owner.as_deref(),
            measured.id.as_deref(),
        ),
        ("delivery", "delivery-12", Some("quotes"), None, None)
    );
    assert_eq!(measured.payload, QuoteReceived::numbered(12));
    let opening = primer(3);
    assert_eq!(
        (opening.aggregate_id.as_str(), opening.namespace.as_deref()),
        ("primer-3", Some("quotes"))
    );
    assert_eq!(opening.payload, QuoteReceived::numbered(3));
}

#[test]
fn given_a_first_number_and_a_size_then_the_batch_holds_that_many_quotes() {
    assert_eq!(batch(20, 10).len(), 10);
    assert_eq!(batch(0, 100).len(), 100);
    assert!(batch(5, 0).is_empty());
}
