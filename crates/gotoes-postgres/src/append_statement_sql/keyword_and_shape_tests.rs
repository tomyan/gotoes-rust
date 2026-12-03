//! Tests over two families of input the fourth adversary review, at
//! 307a501, found untested: every key word of PostgreSQL 16 in the table or
//! sequence name, alone or as a part of a qualified name, which Go writes as
//! given, and every shape of references up to ten events and position 11.
//! Go's `buildAppendStatement` at 9bdd029 is the reference; the golden table
//! checks the text byte for byte for 58 shapes, and these tests carry its
//! rules to every shape in the range.

use super::{AppendParameter, ROW_COLUMNS, append_statement_text};
use crate::TableName;
use crate::table_name::tests::table_name;

/// Every key word of PostgreSQL 16, 471 of them: unreserved, reserved,
/// those that cannot be a function or type name, and those that can only
/// be one. Read from the key-word table of the PostgreSQL 16.15 server.
const KEY_WORDS: &str = "\
    abort absent absolute access action add admin after aggregate all also alter always \
    analyse analyze and any array as asc asensitive assertion assignment asymmetric at \
    atomic attach attribute authorization backward before begin between bigint binary bit \
    boolean both breadth by cache call called cascade cascaded case cast catalog chain char \
    character characteristics check checkpoint class close cluster coalesce collate \
    collation column columns comment comments commit committed compression concurrently \
    configuration conflict connection constraint constraints content continue conversion \
    copy cost create cross csv cube current current_catalog current_date current_role \
    current_schema current_time current_timestamp current_user cursor cycle data database \
    day deallocate dec decimal declare default defaults deferrable deferred definer delete \
    delimiter delimiters depends depth desc detach dictionary disable discard distinct do \
    document domain double drop each else enable encoding encrypted end enum escape event \
    except exclude excluding exclusive execute exists explain expression extension external \
    extract false family fetch filter finalize first float following for force foreign \
    format forward freeze from full function functions generated global grant granted \
    greatest group grouping groups handler having header hold hour identity if ilike \
    immediate immutable implicit import in include including increment indent index indexes \
    inherit inherits initially inline inner inout input insensitive insert instead int \
    integer intersect interval into invoker is isnull isolation join json json_array \
    json_arrayagg json_object json_objectagg key keys label language large last lateral \
    leading leakproof least left level like limit listen load local localtime localtimestamp \
    location lock locked logged mapping match matched materialized maxvalue merge method \
    minute minvalue mode month move name names national natural nchar new next nfc nfd nfkc \
    nfkd no none normalize normalized not nothing notify notnull nowait null nullif nulls \
    numeric object of off offset oids old on only operator option options or order \
    ordinality others out outer over overlaps overlay overriding owned owner parallel \
    parameter parser partial partition passing password placing plans policy position \
    preceding precision prepare prepared preserve primary prior privileges procedural \
    procedure procedures program publication quote range read real reassign recheck \
    recursive ref references referencing refresh reindex relative release rename repeatable \
    replace replica reset restart restrict return returning returns revoke right role \
    rollback rollup routine routines row rows rule savepoint scalar schema schemas scroll \
    search second security select sequence sequences serializable server session \
    session_user set setof sets share show similar simple skip smallint snapshot some sql \
    stable standalone start statement statistics stdin stdout storage stored strict strip \
    subscription substring support symmetric sysid system system_user table tables \
    tablesample tablespace temp template temporary text then ties time timestamp to trailing \
    transaction transform treat trigger trim true truncate trusted type types uescape \
    unbounded uncommitted unencrypted union unique unknown unlisten unlogged until update \
    user using vacuum valid validate validator value values varchar variadic varying verbose \
    version view views volatile when where whitespace window with within without work \
    wrapper write xml xmlattributes xmlconcat xmlelement xmlexists xmlforest xmlnamespaces \
    xmlparse xmlpi xmlroot xmlserialize xmltable year yes zone";

/// The table name the statement is built with before the names are put in
/// its place: a name the check accepts that is in no key word and in no
/// other part of the statement's text.
const TABLE_PLACEHOLDER: &str = "zq_table_placeholder";

/// The statement for `references` with `table` and `sequence` written where
/// the placeholder names were. The sequence's placeholder is a control
/// character, so no name can be mistaken for it.
fn with_names(table: &str, sequence: &str, references: &[Vec<usize>]) -> String {
    let text = append_statement_text(&table_name(TABLE_PLACEHOLDER), "\u{2}", references).sql;
    assert_eq!(text.matches(TABLE_PLACEHOLDER).count(), 2);
    text.replace(TABLE_PLACEHOLDER, table)
        .replace('\u{2}', sequence)
}

/// The names made from `word`: in lower, upper and title case, alone and
/// as each part of a name of two or three parts, as a qualified name is
/// written.
fn names_from(word: &str) -> Vec<String> {
    let mut title = word.to_owned();
    title[..1].make_ascii_uppercase();
    let mut names = Vec::new();
    for spelling in [word.to_owned(), word.to_ascii_uppercase(), title] {
        names.push(format!("{spelling}.events_seq_id_seq"));
        names.push(format!("public.{spelling}"));
        names.push(format!("{spelling}.{spelling}"));
        names.push(format!("{spelling}.{spelling}.{spelling}"));
        names.push(spelling);
    }
    names
}

/// Checks that `table` and `sequence` are written as given, and says
/// whether the statement was built: a table name the check refuses (upper
/// case, or a dot) cannot be given to the builder, as Go's store refuses it
/// before it builds a statement.
fn assert_written_as_given(table: &str, sequence: &str, references: &[Vec<usize>]) -> bool {
    let Ok(checked) = TableName::try_from(table) else {
        return false;
    };
    let built = append_statement_text(&checked, sequence, references).sql;
    let expected = with_names(table, sequence, references);
    assert_eq!(built, expected, "table {table:?}, sequence {sequence:?}");
    true
}

#[test]
fn given_every_postgresql_16_key_word_in_a_name_when_built_then_it_is_written_as_given() {
    let references = vec![Vec::new(), vec![0]];
    let words: Vec<&str> = KEY_WORDS.split_whitespace().collect();
    assert_eq!(words.len(), 471, "every key word of PostgreSQL 16");
    let mut built_with_the_word_as_table = 0;
    for word in words {
        for name in names_from(word) {
            let both = assert_written_as_given(&name, &name, &references);
            let table = assert_written_as_given(&name, "events_seq_id_seq", &references);
            assert!(assert_written_as_given("events", &name, &references));
            assert_eq!(both, table);
            built_with_the_word_as_table += usize::from(table);
        }
    }
    // Each key word alone, in lower case, is a name the check accepts.
    assert_eq!(built_with_the_word_as_table, 471);
}

/// The parameters Go binds for `references`, in order: the creation time,
/// then for each event its ten values followed by its markers.
fn expected_parameters(references: &[Vec<usize>]) -> Vec<AppendParameter> {
    let mut out = vec![AppendParameter::Created];
    for (event, positions) in references.iter().enumerate() {
        out.extend(ROW_COLUMNS.map(|column| AppendParameter::Column { column, event }));
        out.extend((0..positions.len()).map(|marker| AppendParameter::Marker { event, marker }));
    }
    out
}

/// The data expression Go writes for `references`: one `WHEN` branch for
/// each event with markers, each marker a nested `replace`, and an `ELSE`
/// for the rest; or the plain cast when no event has markers.
fn expected_data(references: &[Vec<usize>]) -> String {
    let mut number = 1;
    let mut branches = Vec::new();
    for (event, positions) in references.iter().enumerate() {
        number += 10;
        let mut expression = "i.data".to_owned();
        for position in positions {
            number += 1;
            expression = format!(
                "replace({expression}, ${number}::text, (SELECT seq FROM assigned WHERE idx = {position})::text)"
            );
        }
        if !positions.is_empty() {
            branches.push(format!("WHEN {event} THEN {expression}::jsonb"));
        }
    }
    if branches.is_empty() {
        return "i.data::jsonb".to_owned();
    }
    format!("CASE i.idx {} ELSE i.data::jsonb END", branches.join(" "))
}

/// Every reference list tried: each position from 0 to 11 alone, and all of
/// them in order.
fn reference_lists() -> Vec<Vec<usize>> {
    let mut lists: Vec<Vec<usize>> = (0..=11).map(|position| vec![position]).collect();
    lists.push((0..=11).collect());
    lists
}

fn assert_built_as_go_builds(references: &[Vec<usize>]) {
    let built = append_statement_text(&table_name("events"), "events_seq_id_seq", references);
    let data = format!("\n\t\t\t\t{},\n", expected_data(references));
    assert!(built.sql.contains(&data), "{references:?}: {}", built.sql);
    assert_eq!(
        built.parameters,
        expected_parameters(references),
        "{references:?}"
    );
}

#[test]
fn given_references_in_one_event_or_every_event_of_1_to_10_when_built_then_the_case_is_gos() {
    let mut tried = 0;
    for events in 1..=10 {
        for list in reference_lists() {
            for event in 0..events {
                let mut one = vec![Vec::new(); events];
                one[event].clone_from(&list);
                assert_built_as_go_builds(&one);
                tried += 1;
            }
            assert_built_as_go_builds(&vec![list; events]);
            tried += 1;
        }
    }
    assert_eq!(tried, 13 * (55 + 10), "every shape in the range");
}
