use pretty_assertions::assert_eq;

use super::*;

const ENDLESS: &str =
    "with recursive n(i) as (select 1 union all select i+1 from n) select max(i) from n";

// Covers: a query that goes on for minutes keeping its caller waiting; one
// ended for its time told as cancelled, or for a cancel as slow; and the end of
// one lookup's time ending the next on the connection
// Owner: pure unit
#[test]
fn a_query_ends_with_its_time_or_a_cancel() {
    let mut connection = Connection::open_in_memory().unwrap();
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let run = |connection: &mut Connection, longest, cancellation: &CancellationToken, sql| {
        within(longest, connection, cancellation, |connection| {
            Ok(connection.query_row(sql, [], |row| row.get::<_, i64>(0))?)
        })
        .map_err(|error| error.to_string())
    };
    let live = CancellationToken::new();
    let ended = [
        run(&mut connection, Duration::ZERO, &live, ENDLESS),
        run(&mut connection, Duration::MAX, &cancelled, ENDLESS),
    ];
    let messages = [
        "sessions lookup gave up after 0 seconds; try rarer words or a narrower scope",
        "sessions lookup cancelled",
    ];
    assert_eq!(ended, messages.map(|message| Err(message.to_owned())));

    let long = "with recursive n(i) as (select 1 union all select i+1 from n where i<100000)
        select max(i) from n";
    let after = connection.query_row(long, [], |row| row.get(0));
    assert_eq!(after, Ok(100_000));
}
