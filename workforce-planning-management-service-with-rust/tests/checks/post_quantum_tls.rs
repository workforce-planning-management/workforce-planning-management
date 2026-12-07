//! What the service offers on the connections it opens (WPM-R312): the first message of a real TLS handshake, read from a local
//! socket. It shows the offer, not what any particular server chooses: a server or a proxy without the hybrid still negotiates a
//! classical group.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread::JoinHandle;
use std::time::Duration;

use workforce_planning_management::shared_cache::install_tls_provider;

/// IANA `X25519MLKEM768`.
const HYBRID: u16 = 0x11EC;

/// Accept one connection and return the body of its first TLS record, then hang up.
fn first_record() -> (SocketAddr, JoinHandle<Vec<u8>>) {
    first_record_after(|_| {})
}

/// [`first_record`] for a protocol that speaks in the clear before TLS starts.
fn first_record_after(preamble: fn(&mut TcpStream)) -> (SocketAddr, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    let reader = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        preamble(&mut stream);
        let mut header = [0_u8; 5];
        stream.read_exact(&mut header).expect("record header");
        assert_eq!(header[0], 0x16, "not a TLS handshake record");
        let mut body = vec![0_u8; usize::from(u16::from_be_bytes([header[3], header[4]]))];
        stream.read_exact(&mut body).expect("record body");
        body
    });
    (address, reader)
}

/// Bytes taken from the front of a `ClientHello`.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize) -> &'a [u8] {
        let (head, tail) = self.0.split_at(count);
        self.0 = tail;
        head
    }

    fn number(&mut self, width: usize) -> usize {
        self.take(width)
            .iter()
            .fold(0, |sum, byte| sum * 256 + usize::from(*byte))
    }

    fn vector(&mut self, width: usize) -> &'a [u8] {
        let length = self.number(width);
        self.take(length)
    }
}

/// The groups a `ClientHello` lists, and the groups it sends a key share for.
fn offered(hello: &[u8]) -> (Vec<usize>, Vec<usize>) {
    let mut hello = Cursor(hello);
    assert_eq!(hello.number(1), 1, "not a ClientHello");
    hello.take(3 + 2 + 32); // length, legacy version, random
    hello.vector(1); // session id
    hello.vector(2); // cipher suites
    hello.vector(1); // compression
    let mut extensions = Cursor(hello.vector(2));
    let (mut groups, mut shares) = (Vec::new(), Vec::new());
    while !extensions.0.is_empty() {
        let kind = extensions.number(2);
        let mut data = Cursor(extensions.vector(2));
        if kind == 10 {
            let mut list = Cursor(data.vector(2));
            while !list.0.is_empty() {
                groups.push(list.number(2));
            }
        } else if kind == 51 {
            let mut list = Cursor(data.vector(2));
            while !list.0.is_empty() {
                shares.push(list.number(2));
                list.vector(2);
            }
        }
    }
    (groups, shares)
}

fn assert_hybrid_first(hello: &[u8]) {
    let (groups, shares) = offered(hello);
    let hybrid = usize::from(HYBRID);
    assert_eq!(
        groups.first(),
        Some(&hybrid),
        "the hybrid is not preferred: {groups:04x?}"
    );
    assert!(
        shares.contains(&hybrid),
        "no hybrid key share: {shares:04x?}"
    );
    assert!(
        groups.len() > 1,
        "no classical group is left for an old server: {groups:04x?}"
    );
}

#[tokio::test]
async fn an_https_request_offers_the_hybrid_group_first() {
    install_tls_provider();
    let (address, hello) = first_record();
    // The listener hangs up after the first record, so the request itself fails.
    let _ = reqwest::Client::new()
        .get(format!("https://{address}/"))
        .send()
        .await;
    assert_hybrid_first(&hello.join().expect("listener"));
}

#[tokio::test]
async fn a_rediss_connection_offers_the_hybrid_group_first() {
    install_tls_provider();
    let (address, hello) = first_record();
    let client = redis::Client::open(format!("rediss://{address}/")).expect("url");
    let _ = client.get_multiplexed_async_connection().await;
    assert_hybrid_first(&hello.join().expect("listener"));
}

/// Answer PostgreSQL's 8-byte `SSLRequest` with "yes".
fn accept_postgres_ssl_request(stream: &mut TcpStream) {
    let mut request = [0_u8; 8];
    stream.read_exact(&mut request).expect("SSLRequest");
    stream.write_all(b"S").expect("answer");
}

#[tokio::test]
async fn a_database_connection_offers_the_hybrid_group_first() {
    let (address, hello) = first_record_after(accept_postgres_ssl_request);
    let url = format!("postgres://wpm@{address}/wpm?sslmode=require");
    let _ = <sqlx::PgConnection as sqlx::Connection>::connect(&url).await;
    assert_hybrid_first(&hello.join().expect("listener"));
}
