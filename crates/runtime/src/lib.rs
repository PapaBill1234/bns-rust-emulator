//! Thread-per-core shard executor: event loop, timers, cross-shard queues, job pool and the I/O backends (Linux and Windows). It drives a `contract::stack::Stack` on each shard.
//!
//! Status: empty. The crate agent fills it in step 2 of the Rust port brief.
#![deny(unsafe_op_in_unsafe_fn)]
// `unsafe` is allowed in this crate only. Each `unsafe` block has a `// SAFETY:` comment.
