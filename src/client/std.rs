//! # Vdir std client
//!
//! [`VdirClientStd`], the blocking implementation of [`VdirClient`],
//! answering every request with pimalaya-stream's [`FsHost`].

use core::{future::Future, pin::pin};

use alloc::boxed::Box;

use io_free::{
    buffer::ReadBufferNone,
    fs::{Fs, FsOutput, FsYield},
    pump::{Pump, PumpState},
};
use pimalaya_stream::fs::FsHost;

use crate::{
    client::{VdirClient, error::VdirClientError},
    item::VdirRandom,
    path::VdirPath,
};

/// Std-blocking Vdir client: a root, every request answered with
/// pimalaya-stream's [`FsHost`], random bytes drawn from the system
/// entropy source.
#[derive(Debug)]
pub struct VdirClientStd {
    /// The root the collections are listed under.
    pub root: VdirPath,
    /// Acknowledge the sync requests without flushing anything.
    ///
    /// Off by default: a write reported done is on stable storage, at
    /// the cost of a flush of each file written and one of its
    /// collection. On, a bulk import runs at the speed of the page
    /// cache, and a power cut may lose or truncate the items and the
    /// metadata written shortly before it.
    pub skip_sync: bool,
    host: FsHost,
}

impl VdirClientStd {
    /// Builds a client rooted at `root`. No filesystem check is
    /// performed at construction time.
    pub fn new(root: impl Into<VdirPath>) -> Self {
        Self {
            root: root.into(),
            skip_sync: false,
            host: Default::default(),
        }
    }
}

impl VdirClient for VdirClientStd {
    fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, VdirClientError>
    where
        F: Future<Output = Result<T, E>>,
        VdirClientError: From<E>,
    {
        let coroutine = pin!(coroutine);
        let mut buffer = ReadBufferNone::default();
        let mut pump = Pump::<Fs, _, _>::new(coroutine, &mut buffer);

        let output = loop {
            match pump.resume() {
                PumpState::Complete(output) => break output,
                PumpState::Yielded {
                    request: FsYield::FileSync(_),
                    answer,
                } if self.skip_sync => answer.reply(FsOutput::FileSync(Ok(()))),
                PumpState::Yielded {
                    request: FsYield::DirSync(_),
                    answer,
                } if self.skip_sync => answer.reply(FsOutput::DirSync(Ok(()))),
                PumpState::Yielded { request, answer } => self.host.answer(request, answer),
            }
        };

        Ok(output?)
    }

    fn root(&self) -> &VdirPath {
        &self.root
    }

    fn random(&mut self) -> Result<VdirRandom, VdirClientError> {
        VdirRandom::draw().map_err(|err| VdirClientError::Random(Box::new(err)))
    }
}
