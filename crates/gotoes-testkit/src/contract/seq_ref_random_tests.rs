//! Tests of the random case's generator, so that a seed always gives the
//! same payloads: `SplitMix64`'s published first outputs, and the content
//! one seed gives.

use super::seq_ref_random::{Numbers, clock_seed, random_content};

#[test]
fn given_the_seed_zero_then_the_numbers_are_split_mix_64s() {
    let mut numbers = Numbers(0);

    let first = [numbers.next(), numbers.next(), numbers.next()];

    assert_eq!(
        first,
        [
            0xE220_A839_7B1D_CDAF,
            0x6E78_9E6A_A1B9_65F4,
            0x06C4_5D18_8009_454F
        ]
    );
}

#[test]
fn given_a_seed_then_the_draws_are_in_their_ranges() {
    let mut numbers = Numbers(11);
    for _ in 0..1000 {
        assert!(numbers.below(7) < 7);
        assert!(numbers.position_below(5) < 5);
        assert!(numbers.marker_like() >= 0);
    }
}

#[test]
fn given_a_seed_then_the_content_is_always_the_same() {
    let mut numbers = Numbers(7);
    let contents: Vec<String> = (0..4)
        .map(|position| {
            serde_json::to_string(&random_content(&mut numbers, position)).expect("JSON")
        })
        .collect();

    assert_eq!(contents.join("\n"), EXPECTED);
}

/// What the seed 7 gives for the first four positions.
const EXPECTED: &str = concat!(
    r#"{"refs":[],"Nested":{},"ints":[2163293228050946,3810556812210252212,4423073764431535,3908611615324129407,8957146621878093116,8625555062807122234,370132187115416001],"floats":[11693536145784.346,6610931919379.936,5.71037964025976e+18,9765679955424916.0,5709602113817153.0,55607343918101.59,16658552337046.783],"strings":["51947643683389182","38128224054089190","68162948761465549","6153955352922951","7888269172470827","47080995384433728","2898623346569960"]}"#,
    "\n",
    r#"{"refs":[{"batch_index":0},{"batch_index":0}],"Nested":{"ref":{"batch_index":0}},"ints":[3976743006160551,6239847648051353,62069237369365477],"floats":[9.022449087304992e+16,4451170526620.035,9512943374544.398],"strings":["1065161682701962","99774830844088246","2036324700090982689"]}"#,
    "\n",
    r#"{"refs":[],"Nested":{"ref":{"batch_index":1}},"ints":[8552294544402479,2191134889935373,3571984242544300,5228109576647829,6102522519040753331,9054352753510499492,88625514558433436,71153174026371585,96361472889044628,89326075447411895,8308128291222188],"floats":[437204093479568.94,1201009944706681.0,13487764822823.107,1777653349063.9634,8602579798070.531,113964185140641.9,10890376772527.129,2.0654808429585224e+16,71912418662913.38,4834141499612.402,7858877412349.459],"strings":["2159196478435053","6415866944332532321","29357966365906655","6889620723316697153","1131477562697191","44052134576708850","3606880530146714963","4853375560834771","1759720685800336","54825793115991771","1863782506989377555"]}"#,
    "\n",
    r#"{"refs":[{"batch_index":0}],"Nested":{},"ints":[4350135817975944,9070233352284552887,2686433234851571259],"floats":[3433257036661.6514,141106279317328.2,7127331734251853.0],"strings":["61391014854481823","3244523889245465027","1366403168817432"]}"#,
);

#[test]
fn given_the_clock_then_the_seed_is_the_nanoseconds_since_1970() {
    let seed = clock_seed();

    assert!(seed > 1_700_000_000_000_000_000, "{seed}");
}
