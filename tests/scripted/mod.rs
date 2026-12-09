//! # Scripted hosts
//!
//! [`script`] and [`run`] answer a coroutine from a script: each request
//! it asks must be the next step, compared whole, and gets the step's
//! reply. [`host`] answers each request with a function instead, for
//! tests about what a coroutine finds rather than the order it asks.
//!
//! [`fs`] and [`random`] are the modules of a test catalogue: the first
//! answers each request with a function, the second gives the bytes of
//! [`random()`] and counts its draws.

#![allow(dead_code)]

use core::{future::Future, pin::pin};

use alloc::{string::String, vec::Vec};

use io_free::{
    buffer::ReadBufferNone,
    fs::{
        Fs, FsError, FsOutput, FsYield,
        dir::{FsDirEntry, FsDirRemoveParams},
        file::{FsFileWriteMode, FsFileWriteParams},
        path::{FsKind, FsMeta, FsPath, FsPathPair},
    },
    pump::{Pump, PumpState},
};
use io_vdir::item::VdirRandom;

/// One filesystem request, as the coroutine asked it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Ask {
    /// [`FsPathMeta`](io_free::fs::path::FsPathMeta) of this path.
    Meta(String),
    /// [`FsPathRename`](io_free::fs::path::FsPathRename) from, to.
    Rename(String, String),
    /// [`FsDirRead`](io_free::fs::dir::FsDirRead) of this path.
    DirRead(String),
    /// [`FsDirCreate`](io_free::fs::dir::FsDirCreate) of this path.
    DirCreate(String),
    /// Recursive [`FsDirRemove`](io_free::fs::dir::FsDirRemove) of this
    /// path.
    DirRemove(String),
    /// [`FsDirSync`](io_free::fs::dir::FsDirSync) of this path.
    DirSync(String),
    /// [`FsFileRead`](io_free::fs::file::FsFileRead) of this path.
    FileRead(String),
    /// [`FsFileWrite`](io_free::fs::file::FsFileWrite) creating this path
    /// new and empty ([`FsFileWriteMode::CreateNew`]).
    FileCreate(String),
    /// [`FsFileWrite`](io_free::fs::file::FsFileWrite) of these bytes as
    /// the whole file at this path ([`FsFileWriteMode::Create`]).
    FileWrite(String, Vec<u8>),
    /// [`FsFileRemove`](io_free::fs::file::FsFileRemove) of this path.
    FileRemove(String),
    /// [`FsFileCopy`](io_free::fs::file::FsFileCopy) from, to.
    FileCopy(String, String),
    /// [`FsFileSync`](io_free::fs::file::FsFileSync) of this path.
    FileSync(String),
}

impl Ask {
    /// The step asking this request and answered `reply`.
    pub fn then(self, reply: Reply) -> Step {
        Step { ask: self, reply }
    }

    /// The step asking this request and answered done.
    pub fn done(self) -> Step {
        self.then(Reply::Done)
    }

    /// The step asking this request and failed with `err`.
    pub fn fail(self, err: FsError) -> Step {
        self.then(Reply::Fail(err))
    }
}

/// The requests, by name.
impl Ask {
    /// [`Ask::Meta`] of `path`.
    pub fn meta(path: &str) -> Ask {
        Ask::Meta(path.into())
    }

    /// [`Ask::Rename`] of `from` to `to`.
    pub fn rename(from: &str, to: &str) -> Ask {
        Ask::Rename(from.into(), to.into())
    }

    /// [`Ask::DirRead`] of `path`.
    pub fn dir_read(path: &str) -> Ask {
        Ask::DirRead(path.into())
    }

    /// [`Ask::DirCreate`] of `path`.
    pub fn dir_create(path: &str) -> Ask {
        Ask::DirCreate(path.into())
    }

    /// [`Ask::DirRemove`] of `path`.
    pub fn dir_remove(path: &str) -> Ask {
        Ask::DirRemove(path.into())
    }

    /// [`Ask::DirSync`] of `path`.
    pub fn dir_sync(path: &str) -> Ask {
        Ask::DirSync(path.into())
    }

    /// [`Ask::FileRead`] of `path`.
    pub fn file_read(path: &str) -> Ask {
        Ask::FileRead(path.into())
    }

    /// [`Ask::FileCreate`] of `path`.
    pub fn file_create(path: &str) -> Ask {
        Ask::FileCreate(path.into())
    }

    /// [`Ask::FileWrite`] of `bytes` at `path`.
    pub fn file_write(path: &str, bytes: &[u8]) -> Ask {
        Ask::FileWrite(path.into(), bytes.into())
    }

    /// [`Ask::FileRemove`] of `path`.
    pub fn file_remove(path: &str) -> Ask {
        Ask::FileRemove(path.into())
    }

    /// [`Ask::FileCopy`] of `from` to `to`.
    pub fn file_copy(from: &str, to: &str) -> Ask {
        Ask::FileCopy(from.into(), to.into())
    }

    /// [`Ask::FileSync`] of `path`.
    pub fn file_sync(path: &str) -> Ask {
        Ask::FileSync(path.into())
    }
}

/// How the host answers a request.
#[derive(Clone, Debug)]
pub enum Reply {
    /// A change done, a copy of no byte.
    Done,
    /// What a path is, its other metadata zero.
    Kind(FsKind),
    /// A path's whole metadata.
    Meta(FsMeta),
    /// A directory's entries.
    Entries(Vec<FsDirEntry>),
    /// A file's bytes.
    Bytes(Vec<u8>),
    /// A failure.
    Fail(FsError),
}

/// One request the coroutine must ask, and its reply.
#[derive(Clone, Debug)]
pub struct Step {
    /// The request.
    pub ask: Ask,
    /// The reply.
    pub reply: Reply,
}

/// What a scripted run gave.
#[derive(Debug)]
pub struct Run<T> {
    /// The output of the coroutine.
    pub output: T,
    /// Every request, in order.
    pub asks: Vec<Ask>,
}

/// The reply giving the entries of a directory, each name with its kind.
pub fn entries(names: &[(&str, FsKind)]) -> Reply {
    let entry = |(name, kind): &(&str, FsKind)| FsDirEntry {
        name: (*name).into(),
        kind: *kind,
        link: false,
    };

    Reply::Entries(names.iter().map(entry).collect())
}

/// The reply giving the metadata of a regular file of `len` bytes,
/// modified `secs` seconds after the epoch.
pub fn file(len: u64, secs: u64) -> Reply {
    Reply::Meta(FsMeta {
        kind: FsKind::File,
        len,
        modified: Some(core::time::Duration::from_secs(secs)),
        inode: 0,
    })
}

/// Runs `coroutine` against `steps`, then checks every step was asked.
pub fn script<F: Future>(coroutine: F, steps: &[Step]) -> F::Output {
    run(coroutine, steps).output
}

/// Runs `coroutine` against `steps`, then checks every step was asked,
/// telling every request.
pub fn run<F: Future>(coroutine: F, steps: &[Step]) -> Run<F::Output> {
    let mut steps = steps.iter();

    let run = host(coroutine, |ask| match steps.next() {
        Some(step) if step.ask == *ask => step.reply.clone(),
        Some(step) => panic!("expected {:?}, got {ask:?}", step.ask),
        None => panic!("unexpected {ask:?}"),
    });

    let left: Vec<_> = steps.map(|step| &step.ask).collect();
    assert!(left.is_empty(), "never asked: {left:?}");
    run
}

/// Runs `coroutine`, answering each request with `answer`, telling
/// every request.
pub fn host<F: Future>(coroutine: F, mut answer: impl FnMut(&Ask) -> Reply) -> Run<F::Output> {
    let coroutine = pin!(coroutine);
    let mut buffer = ReadBufferNone::default();
    let mut pump = Pump::<Fs, _, _>::new(coroutine, &mut buffer);
    let mut asks = Vec::new();

    let output = loop {
        let (request, reply_to) = match pump.resume() {
            PumpState::Complete(output) => break output,
            PumpState::Yielded { request, answer } => (request, answer),
        };

        let ask = ask_of(request);
        let reply = answer(&ask);
        asks.push(ask);
        reply_to.reply(output_of(&asks[asks.len() - 1], reply));
    };

    Run { output, asks }
}

/// The [`Ask`] of a request.
fn ask_of(request: FsYield) -> Ask {
    match request {
        FsYield::PathMeta(path) => Ask::Meta(text(&path)),
        FsYield::PathRename(FsPathPair { from, to }) => Ask::Rename(from, to),
        FsYield::DirRead(path) => Ask::DirRead(path),
        FsYield::DirCreate(path) => Ask::DirCreate(path),
        FsYield::DirRemove(FsDirRemoveParams { path, recursive }) => {
            assert!(recursive, "a collection is removed whole");
            Ask::DirRemove(path)
        }
        FsYield::DirSync(path) => Ask::DirSync(path),
        FsYield::FileRead(path) => Ask::FileRead(text(&path)),
        FsYield::FileWrite(FsFileWriteParams {
            path,
            bytes,
            mode,
            private,
        }) => {
            assert!(!private, "{path}");
            match mode {
                FsFileWriteMode::CreateNew => {
                    assert!(bytes.is_empty(), "{path}: a file is created empty");
                    Ask::FileCreate(path)
                }
                FsFileWriteMode::Create => Ask::FileWrite(path, bytes),
                mode => panic!("{path}: a vdir write is no {mode:?}"),
            }
        }
        FsYield::FileRemove(path) => Ask::FileRemove(path),
        FsYield::FileCopy(FsPathPair { from, to }) => Ask::FileCopy(from, to),
        FsYield::FileSync(path) => Ask::FileSync(path),
        _ => panic!("a vdir coroutine asks no ranged, truncating or canonical request"),
    }
}

/// The text of a path a coroutine asked, built from text.
fn text(path: &FsPath) -> String {
    path.to_str().expect("a vdir path is valid UTF-8").into()
}

/// The host's output answering `ask` with `reply`.
fn output_of(ask: &Ask, reply: Reply) -> FsOutput<'static> {
    let meta = |kind| FsMeta {
        kind,
        len: 0,
        modified: None,
        inode: 0,
    };

    match (ask, reply) {
        (Ask::Meta(_), Reply::Kind(kind)) => FsOutput::PathMeta(Ok(meta(kind))),
        (Ask::Meta(_), Reply::Meta(meta)) => FsOutput::PathMeta(Ok(meta)),
        (Ask::Meta(_), Reply::Fail(err)) => FsOutput::PathMeta(Err(err)),
        (Ask::Rename(..), reply) => FsOutput::PathRename(unit(reply)),
        (Ask::DirRead(_), Reply::Entries(entries)) => FsOutput::DirRead(Ok(entries)),
        (Ask::DirRead(_), Reply::Fail(err)) => FsOutput::DirRead(Err(err)),
        (Ask::DirCreate(_), reply) => FsOutput::DirCreate(unit(reply)),
        (Ask::DirRemove(_), reply) => FsOutput::DirRemove(unit(reply)),
        (Ask::DirSync(_), reply) => FsOutput::DirSync(unit(reply)),
        (Ask::FileRead(_), Reply::Bytes(bytes)) => FsOutput::FileRead(Ok(bytes)),
        (Ask::FileRead(_), Reply::Fail(err)) => FsOutput::FileRead(Err(err)),
        (Ask::FileCreate(_) | Ask::FileWrite(..), reply) => FsOutput::FileWrite(unit(reply)),
        (Ask::FileRemove(_), reply) => FsOutput::FileRemove(unit(reply)),
        (Ask::FileCopy(..), Reply::Done) => FsOutput::FileCopy(Ok(0)),
        (Ask::FileCopy(..), Reply::Fail(err)) => FsOutput::FileCopy(Err(err)),
        (Ask::FileSync(_), reply) => FsOutput::FileSync(unit(reply)),
        (ask, reply) => panic!("no reply {reply:?} to {ask:?}"),
    }
}

/// The reply of a request answering nothing but done or failed.
fn unit(reply: Reply) -> Result<(), FsError> {
    match reply {
        Reply::Done => Ok(()),
        Reply::Fail(err) => Err(err),
        reply => panic!("expected done or a failure, got {reply:?}"),
    }
}

/// The random bytes of every name minted in tests: `0xab` for the
/// temporary file, `0xcd` for the id.
pub fn random() -> VdirRandom {
    VdirRandom {
        tmp: [0xab; 8],
        id: [0xcd; 16],
    }
}

/// The filesystem module of a test catalogue.
pub mod fs {
    use alloc::{boxed::Box, vec::Vec};

    use io_free::{
        app::{self, Serve, ServeAsync},
        buffer::HostBuffers,
        fs::{Fs, FsYield},
        pump::Answer,
        slot,
    };

    use crate::scripted::{Ask, Reply, ask_of, output_of};

    /// Answers each request with [`Self::answer`], telling every request.
    pub struct ScriptedFs {
        /// How each request is answered: by a failure of the test until
        /// set.
        pub answer: Box<dyn FnMut(&Ask) -> Reply + Send>,
        /// Every request, in order.
        pub asks: Vec<Ask>,
    }

    impl app::Module<'_> for ScriptedFs {
        type Vocab = Fs;
        type View = ();

        fn new((): ()) -> Self {
            Self {
                answer: Box::new(|ask| panic!("unexpected {ask:?}")),
                asks: Vec::new(),
            }
        }
    }

    impl<V: app::Slot<slot::Fs, Vocab = Fs>> Serve<Fs, V> for ScriptedFs {
        fn serve<B: HostBuffers>(&mut self, ask: FsYield, answer: Answer<'_, V, B>) {
            let ask = ask_of(ask);
            let reply = (self.answer)(&ask);
            answer.reply(<V as app::Slot<slot::Fs>>::reply(output_of(&ask, reply)));
            self.asks.push(ask);
        }
    }

    impl<V: app::Slot<slot::Fs, Vocab = Fs>> ServeAsync<Fs, V> for ScriptedFs {
        async fn serve<B: HostBuffers>(&mut self, ask: FsYield, answer: Answer<'_, V, B>) {
            Serve::serve(self, ask, answer)
        }
    }

    pub type Module<'a> = ScriptedFs;

    pub type Slot = slot::Fs;
}

/// The random module of a test catalogue.
pub mod random {
    use alloc::vec::Vec;

    use io_free::{
        app::{self, Serve, ServeAsync},
        buffer::HostBuffers,
        pump::Answer,
        random::RandomBytes,
        slot,
        vocab::Yields,
    };
    use io_vdir::item::VdirRandom;

    use crate::scripted::random;

    /// Gives the bytes of [`random()`], counting its draws.
    #[derive(Default)]
    pub struct ScriptedRandom {
        /// How many draws it answered.
        pub drawn: u32,
    }

    impl app::Module<'_> for ScriptedRandom {
        type Vocab = RandomBytes;
        type View = ();

        fn new((): ()) -> Self {
            Self::default()
        }
    }

    impl<V: Yields<RandomBytes>> Serve<RandomBytes, V> for ScriptedRandom {
        fn serve<B: HostBuffers>(&mut self, len: usize, answer: Answer<'_, V, B>) {
            let VdirRandom { tmp, id } = random();
            let bytes: Vec<u8> = tmp.into_iter().chain(id).collect();
            assert_eq!(len, bytes.len(), "a draw asks the bytes of one operation");

            self.drawn += 1;
            answer.reply(V::reply(Ok(bytes)));
        }
    }

    impl<V: Yields<RandomBytes>> ServeAsync<RandomBytes, V> for ScriptedRandom {
        async fn serve<B: HostBuffers>(&mut self, len: usize, answer: Answer<'_, V, B>) {
            Serve::serve(self, len, answer)
        }
    }

    pub type Module<'a> = ScriptedRandom;

    pub type Slot = slot::Random;
}
