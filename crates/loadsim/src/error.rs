//! The error type of the simulator.

/// An error of a load run or of a replay.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A run parameter is not valid.
    #[error("bad parameter: {0}")]
    BadConfig(&'static str),
    /// A shard thread cannot start.
    #[error("cannot start a shard thread: {0}")]
    Spawn(#[source] std::io::Error),
    /// A shard thread ended with a panic. The service or the script has a bug.
    #[error("shard {0} ended with a panic")]
    ShardPanic(u16),
    /// A replay file cannot be read.
    #[error("cannot read the replay file {path}: {source}")]
    ReplayRead {
        /// The file.
        path: std::path::PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A line of a replay file is not valid.
    #[error("replay line {line}: {text}")]
    ReplayParse {
        /// The line number, from 1.
        line: usize,
        /// What is wrong.
        text: String,
    },
    /// The output cannot be written.
    #[error("cannot write the output: {0}")]
    Output(#[from] std::io::Error),
}
