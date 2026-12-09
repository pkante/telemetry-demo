use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::Path;

use crate::event::parse_line;
use crate::job::Job;

/// Feeds every line of `input` to a fresh job and returns its results.
///
/// Lines that are not valid UTF-8 are broken lines: they are skipped like any other line
/// [`parse_line`] rejects, instead of aborting the replay.
pub fn run<J: Job, R: BufRead>(input: R) -> io::Result<Vec<J::Output>> {
    let mut job = J::default();
    for bytes in input.split(b'\n') {
        let bytes = bytes?;
        let Ok(line) = std::str::from_utf8(&bytes) else {
            continue;
        };
        if let Some(event) = parse_line(line.strip_suffix('\r').unwrap_or(line)) {
            job.accept(&event);
        }
    }
    Ok(job.finish())
}

/// Writes results as JSON lines.
pub fn write_json_lines<T: serde::Serialize, W: Write>(rows: &[T], out: W) -> io::Result<()> {
    let mut out = BufWriter::new(out);
    for row in rows {
        serde_json::to_writer(&mut out, row)?;
        out.write_all(b"\n")?;
    }
    out.flush()
}

/// Entry point for job binaries: `<job> --input <events.jsonl|-> --output <results.jsonl|->`.
pub fn replay_main<J: Job>() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |flag: &str| -> String {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or_else(|| "-".to_owned())
    };
    let (input, output) = (arg("--input"), arg("--output"));

    let rows = if input == "-" {
        run::<J, _>(io::stdin().lock())?
    } else {
        run::<J, _>(BufReader::new(File::open(&input)?))?
    };

    if output == "-" {
        write_json_lines(&rows, io::stdout().lock())?;
    } else {
        if let Some(dir) = Path::new(&output).parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_json_lines(&rows, File::create(&output)?)?;
    }
    eprintln!("{}: {} rows", J::NAME, rows.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::RawEvent;

    #[derive(Default)]
    struct EventIds(Vec<String>);

    impl Job for EventIds {
        type Output = String;
        const NAME: &'static str = "event_ids";

        fn accept(&mut self, event: &RawEvent) {
            self.0.extend(event.event_id.clone());
        }

        fn finish(self) -> Vec<String> {
            self.0
        }
    }

    #[test]
    fn broken_utf8_lines_are_skipped() {
        let mut input = b"{\"event_id\":\"e1\"}\n".to_vec();
        input.extend_from_slice(b"{\"event_id\":\"bad\xff\xfe\"}\n");
        input.extend_from_slice(b"\xc3\n");
        input.extend_from_slice(b"{\"event_id\":\"e2\"}\r\n");
        input.extend_from_slice(b"{\"event_id\":\"e3\"}");
        let ids = run::<EventIds, _>(input.as_slice()).expect("replay succeeds");
        assert_eq!(ids, ["e1", "e2", "e3"]);
    }
}
