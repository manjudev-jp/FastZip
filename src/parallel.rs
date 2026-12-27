use anyhow::{Context, Result};
use std::{sync::mpsc::sync_channel, thread};

pub(crate) fn workers(max: usize) -> usize {
    thread::available_parallelism()
        .map_or(1, usize::from)
        .min(max)
}

// Strided lanes keep the writer in archive order. Each lane has at most one
// queued result and one in progress, including when the first file is slow.
pub(crate) fn ordered<T: Sync, R: Send, F: FnMut(&T) -> Result<R> + Send>(
    input: &[T],
    width: usize,
    prepare: impl Fn() -> F,
    mut consume: impl FnMut(&T, R) -> Result<()>,
) -> Result<()> {
    let width = width.min(input.len());
    if width <= 1 {
        let mut prepare = prepare();
        for value in input {
            consume(value, prepare(value)?)?;
        }
        return Ok(());
    }
    thread::scope(|scope| {
        let mut receivers = Vec::with_capacity(width);
        for lane in 0..width {
            let (tx, rx) = sync_channel(1);
            receivers.push(rx);
            let mut work = prepare();
            thread::Builder::new().spawn_scoped(scope, move || {
                for item in input.iter().skip(lane).step_by(width) {
                    let result = work(item);
                    let failed = result.is_err();
                    if tx.send(result).is_err() || failed {
                        break;
                    }
                }
            })?;
        }
        for (i, item) in input.iter().enumerate() {
            let value = receivers[i % width]
                .recv()
                .context("並列処理が中断されました")??;
            consume(item, value)?;
        }
        Ok(())
    })
}
