use std::{
    fs::{self, File, OpenOptions},
    path::Path,
    sync::Mutex,
};
const KEEP: usize = 5;
fn rotate(dir: &Path) -> std::io::Result<File> {
    let file = |n: usize| {
        dir.join(if n == 0 {
            format!("{}.log", crate::NAME)
        } else {
            format!("{}.{n}.log", crate::NAME)
        })
    };
    if file(0).is_file() {
        for i in (0..KEEP).rev() {
            let from = file(i);
            if from.is_file() && fs::rename(&from, file(i + 1)).is_err() {
                // If a reader holds a file open, preserve the old events and append a session header.
                break;
            }
        }
    }
    OpenOptions::new().create(true).append(true).open(file(0))
}
pub fn start() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        let Ok(file) = rotate(&crate::plugin_dir()) else {
            return false;
        };
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .try_init()
            .is_ok()
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn current_and_five_previous_sessions() {
        let path = std::env::temp_dir().join(format!(
            "vss-logs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        for i in 1..=8 {
            writeln!(rotate(&path).unwrap(), "session {i}").unwrap();
        }
        assert_eq!(fs::read_dir(&path).unwrap().count(), 6);
        for i in 0..=KEEP {
            let file = path.join(if i == 0 {
                "EliteSecurity.log".to_owned()
            } else {
                format!("EliteSecurity.{i}.log")
            });
            assert_eq!(
                fs::read_to_string(&file).unwrap().trim(),
                format!("session {}", 8 - i)
            );
            fs::remove_file(file).unwrap();
        }
        fs::remove_dir(path).unwrap();
    }
}
