//! The front door: an SSH server that knows one subsystem and nothing else. Any key is an
//! account.

use std::future::ready;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use russh::keys::{HashAlg, PrivateKey};
use russh::server::{
    Auth, ChannelOpenHandle, Config, Handler, Msg, Session, VerifiedPublicKey, start_stream,
};
use russh::{Channel, ChannelId, MethodKind, MethodSet, Pty};
use sapien::host::{SERVICE, Who};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, timeout, timeout_at};

use super::lobby::Lobby;
use super::network::Network;
use super::tally::{Place, Tally};
use super::{LAST_WORDS, caller};

/// How many connections there can be at once: enough for 100 full games, and for people on
/// their way in or out.
pub(super) const CONNECTIONS: usize = 500;
/// How many of them can come from one network.
pub(super) const NEARBY: usize = 20;
/// How much of what somebody sends waits here until it is read, in bytes. Nobody has to
/// say more than 1 kB at once, and what waits for all of them has to fit in memory: in
/// packets of one byte it takes about 20 times as much there.
const WINDOW: u32 = 16 * 1024;
/// How long somebody may take from connecting to asking for a game.
const PATIENCE: Duration = Duration::from_secs(10);

fn config(key: PrivateKey) -> Config {
    let mut config = Config::default();
    config.keys = vec![key];
    config.methods = MethodSet::from(&[MethodKind::PublicKey][..]);
    // Every client asks without a key first, to hear what is possible.
    config.auth_rejection_time_initial = Some(Duration::ZERO);
    config.max_channels = 1;
    config.window_size = WINDOW;
    config.keepalive_interval = Some(Duration::from_secs(5));
    config.keepalive_max = 3;
    config.inactivity_timeout = Some(Duration::from_secs(60));
    config
}

/// How many can still come in.
#[derive(Debug)]
pub(super) struct Places {
    all: Tally<()>,
    nearby: Tally<Network>,
}

impl Places {
    pub fn new() -> Self {
        Self {
            all: Tally::new(CONNECTIONS),
            nearby: Tally::new(NEARBY),
        }
    }

    /// A place for one more from this network, until it is dropped, if there is one.
    pub fn take(&self, from: Network) -> Option<[Place; 2]> {
        Some([self.nearby.take(from)?, self.all.take(())?])
    }
}

/// Answers whoever comes, for ever.
pub(super) async fn open(listener: TcpListener, key: PrivateKey, lobby: Arc<Lobby>) {
    let config = Arc::new(config(key));
    let places = Places::new();
    loop {
        let Ok((stream, from)) = listener.accept().await else {
            // Such as for too many open files, which passes.
            sleep(Duration::from_millis(100)).await;
            continue;
        };
        // Whoever finds no place is let go at once, and tries again.
        let from = Network::of(from.ip());
        let Some(place) = places.take(from) else {
            continue;
        };
        let (config, lobby) = (Arc::clone(&config), Arc::clone(&lobby));
        tokio::spawn(async move {
            Box::pin(answer(stream, from, config, &lobby)).await;
            drop(place);
        });
    }
}

/// Sees somebody through one connection.
async fn answer(stream: TcpStream, from: Network, config: Arc<Config>, lobby: &Arc<Lobby>) {
    // A view must not wait for the next one to share a packet. It only comes later if
    // this fails.
    let _ = stream.set_nodelay(true);
    let by = Instant::now() + PATIENCE;
    let (asks, asked) = oneshot::channel();
    let visitor = Visitor {
        who: None,
        channel: None,
        asks: Some(asks),
    };
    let started = timeout_at(by, start_stream(config, stream, visitor)).await;
    let Ok(Ok((_, session))) = started else {
        return;
    };
    let mut session = pin!(session);
    let visit = async {
        if let Ok(Ok((who, channel))) = timeout_at(by, asked).await {
            let comer = lobby.comer(who, from);
            caller::serve(channel.into_stream(), comer, lobby, by).await;
        }
    };
    tokio::select! {
        _ = &mut session => {}
        () = visit => {
            // What they were told last has to get out.
            let _ = timeout(LAST_WORDS, session).await;
        }
    }
}

/// Somebody at the door.
struct Visitor {
    /// Whose key they have proven to have.
    who: Option<Who>,
    channel: Option<Channel<Msg>>,
    /// To say so when they ask for a game, once.
    asks: Option<oneshot::Sender<(Who, Channel<Msg>)>>,
}

// The library answers none of the requests by itself, and a client would wait for ever.
// Forwarding of every kind and the agent it does turn down.
impl Handler for Visitor {
    type Error = russh::Error;

    fn auth_publickey(
        &mut self,
        _: &str,
        key: VerifiedPublicKey<'_>,
    ) -> impl Future<Output = Result<Auth, Self::Error>> + Send {
        self.who = key
            .public_key
            .fingerprint(HashAlg::Sha256)
            .sha256()
            .map(Who);
        ready(Ok(Auth::Accept))
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channel = Some(channel);
        reply.accept().await;
        Ok(())
    }

    fn subsystem_request(
        &mut self,
        id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        if name == SERVICE
            && let (Some(who), Some(channel)) = (self.who, self.channel.take())
            && let Some(asks) = self.asks.take()
        {
            let answered = session.channel_success(id);
            // If nobody waits for it any more, the time to ask was up.
            let _ = asks.send((who, channel));
            return ready(answered);
        }
        ready(session.channel_failure(id))
    }

    fn shell_request(
        &mut self,
        id: ChannelId,
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        ready(session.channel_failure(id))
    }

    fn exec_request(
        &mut self,
        id: ChannelId,
        _: &[u8],
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        ready(session.channel_failure(id))
    }

    fn pty_request(
        &mut self,
        id: ChannelId,
        _: &str,
        _: u32,
        _: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        ready(session.channel_failure(id))
    }

    fn env_request(
        &mut self,
        id: ChannelId,
        _: &str,
        _: &str,
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        ready(session.channel_failure(id))
    }

    fn x11_request(
        &mut self,
        id: ChannelId,
        _: bool,
        _: &str,
        _: &str,
        _: u32,
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        ready(session.channel_failure(id))
    }
}
