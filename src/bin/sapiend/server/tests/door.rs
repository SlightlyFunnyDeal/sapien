//! The door, over a network of this machine's own. A client of the library's asks for an
//! answer where `ssh` asks for none.

use std::future::ready;

use russh::client::{Config, Handle, Handler, connect};
use russh::keys::ssh_key::private::Ed25519Keypair;
use russh::keys::{PrivateKey, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{ChannelMsg, Error};
use sapien::host::SERVICE;
use tokio::net::{TcpListener, TcpStream};

use super::*;
use crate::server::door::{CONNECTIONS, NEARBY, Places, open};

/// Opens the door, and returns where it is.
async fn door(folder: &Folder) -> SocketAddr {
    let lobby = lobby(folder);
    let key = Keeper::new(&folder.0).unwrap().key().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(open(listener, key, lobby));
    address
}

/// Whoever calls, and takes any server for the right one.
struct Caller;

impl Handler for Caller {
    type Error = Error;

    fn check_server_key(
        &mut self,
        _: &PublicKeyOrCertificate,
    ) -> impl Future<Output = Result<bool, Error>> + Send {
        ready(Ok(true))
    }
}

/// Somebody with a key, whom a door of this test's own has let in.
async fn visit(folder: &Folder) -> Handle<Caller> {
    let config = Arc::new(Config::default());
    let mut caller = connect(config, door(folder).await, Caller).await.unwrap();
    let key = PrivateKey::from(Ed25519Keypair::from_seed(&[7; 32]));
    let key = PrivateKeyWithHashAlg::new(Arc::new(key), None);
    let let_in = caller.authenticate_publickey("sapien", key).await.unwrap();
    assert!(let_in.success());
    caller
}

#[tokio::test]
async fn variables_and_the_agent_are_refused_and_the_game_is_not() {
    let folder = Folder::new("extras");
    let caller = visit(&folder).await;
    let mut channel = caller.channel_open_session().await.unwrap();
    channel.set_env(true, "LC_ALL", "evil").await.unwrap();
    let answer = channel.wait().await;
    assert!(matches!(answer, Some(ChannelMsg::Failure)), "{answer:?}");
    channel.agent_forward(true).await.unwrap();
    let answer = channel.wait().await;
    assert!(matches!(answer, Some(ChannelMsg::Failure)), "{answer:?}");
    channel.request_subsystem(true, SERVICE).await.unwrap();
    let answer = channel.wait().await;
    assert!(matches!(answer, Some(ChannelMsg::Success)), "{answer:?}");
}

#[tokio::test]
async fn a_connection_is_good_for_one_game() {
    let folder = Folder::new("one");
    let caller = visit(&folder).await;
    let mut channel = caller.channel_open_session().await.unwrap();
    let another = caller.channel_open_session().await;
    assert!(
        matches!(another, Err(Error::ChannelOpenFailure(_))),
        "{another:?}"
    );
    for is_first in [true, false] {
        channel.request_subsystem(true, SERVICE).await.unwrap();
        // The game says hello in between.
        let answer = loop {
            match channel.wait().await {
                Some(ChannelMsg::Data { .. } | ChannelMsg::WindowAdjusted { .. }) => {}
                answer => break answer,
            }
        };
        let is_in = matches!(answer, Some(ChannelMsg::Success));
        assert_eq!(is_in, is_first, "{answer:?}");
    }
}

/// Whether there is a place for one more, who then has it.
async fn call(address: SocketAddr) -> Option<TcpStream> {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let mut first = [0; 4];
    let is_in = stream.read_exact(&mut first).await.is_ok();
    is_in.then(|| {
        assert_eq!(&first, b"SSH-");
        stream
    })
}

#[tokio::test]
async fn a_network_has_only_so_many_connections_and_a_place_that_is_left_is_free() {
    let folder = Folder::new("places");
    let address = door(&folder).await;
    let mut inside = Vec::new();
    for _ in 0..NEARBY {
        inside.push(call(address).await.expect("there is room"));
    }
    assert!(call(address).await.is_none());
    inside.pop();
    let by = Instant::now() + Duration::from_secs(5);
    while call(address).await.is_none() {
        assert!(Instant::now() < by, "the place is never free");
    }
}

#[test]
fn nobody_can_keep_the_others_out_and_there_are_only_so_many_places() {
    let places = Places::new();
    let from = |at: usize, how_many: usize| -> Vec<_> {
        (0..how_many)
            .map_while(|_| places.take(house(at)))
            .collect()
    };
    let greedy = from(0, CONNECTIONS);
    assert_eq!(greedy.len(), NEARBY);
    assert!(greedy.len() * 20 <= CONNECTIONS);
    let others: Vec<_> = (1..200).flat_map(|at| from(at, 7)).collect();
    assert_eq!(others.len(), CONNECTIONS - NEARBY);
    drop(greedy);
    assert_eq!(from(0, 1).len(), 1, "somebody left");
}

#[tokio::test]
async fn little_is_taken_from_somebody_who_has_not_asked_for_a_game() {
    let folder = Folder::new("window");
    let caller = visit(&folder).await;
    let channel = caller.channel_open_session().await.unwrap();
    let takes = async |much: u32| {
        let noise = vec![7; much as usize];
        let sent = channel.data(&noise[..]);
        tokio::time::timeout(Duration::from_secs(1), sent)
            .await
            .is_ok()
    };
    assert!(takes(16 * 1024).await);
    assert!(!takes(1).await);
}
