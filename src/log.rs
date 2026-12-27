//! What midden did and how long it took, in a file to read when something goes
//! wrong. It has the names of folders in it, and never leaves this Mac.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::panic;
use std::path::Path;
use std::sync::Mutex;

use tracing::Level;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The file starts again beyond this, keeping the last one beside it.
const MOST_BYTES: u64 = 2_000_000;

/// Sends everything midden says to `file`, and only trouble from the libraries.
pub fn start(file: &Path) -> io::Result<()> {
    let writer = Mutex::new(open(file)?);
    let wanted = Targets::new()
        .with_default(Level::WARN)
        .with_target("midden", Level::DEBUG);
    let lines = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_timer(LocalTime)
        .with_ansi(false);
    tracing_subscriber::registry()
        .with(wanted)
        .with(lines)
        .try_init()
        .map_err(io::Error::other)?;

    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        tracing::error!("{panic}");
        usual(panic);
    }));
    Ok(())
}

fn open(file: &Path) -> io::Result<File> {
    if let Some(folder) = file.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    if fs::metadata(file).is_ok_and(|log| log.len() > MOST_BYTES) {
        fs::rename(file, file.with_extension("old.log"))?;
    }
    OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(file)
}

struct LocalTime;

impl FormatTime for LocalTime {
    fn format_time(&self, writer: &mut Writer<'_>) -> std::fmt::Result {
        let now = jiff::ZonedDateTime::now();
        write!(writer, "{}", now.strftime("%Y-%m-%d %H:%M:%S%.3f"))
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;
    use std::io::Write;

    use super::{MOST_BYTES, open};

    #[test]
    fn starts_again_once_it_is_long_and_keeps_the_last_one() -> Result<(), Box<dyn Error>> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("logs/midden.log");
        writeln!(open(&file)?, "first")?;
        writeln!(open(&file)?, "second")?;
        assert_eq!(fs::read_to_string(&file)?, "first\nsecond\n");

        open(&file)?.set_len(MOST_BYTES + 1)?;
        writeln!(open(&file)?, "third")?;
        assert_eq!(fs::read_to_string(&file)?, "third\n");
        let last = fs::metadata(folder.path().join("logs/midden.old.log"))?;
        assert_eq!(last.len(), MOST_BYTES + 1);
        Ok(())
    }
}
