//! Racing socket addresses, so a dead address family cannot eat the whole
//! connect budget.
//!
//! DNS may return a dozen addresses, six IPv6 first, and some networks and
//! VPNs silently drop that family's SYNs: nothing answers, nothing refuses,
//! so trying each address in turn lets the dead family spend the entire
//! budget before the working one is ever tried. Browsers and curl race
//! their addresses for exactly this reason, and so do we now: attempts
//! start 250 ms apart (sooner when an earlier attempt has already failed),
//! the first success wins, and the losers are bounded by their own connect
//! timeout and dropped with the channel.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, Either, LazyBuffers, NextTimeout, Transport,
};

/// How long to wait for an attempt before starting the next one beside it.
const STAGGER: Duration = Duration::from_millis(250);

/// Connects to the first of `addrs` that answers, racing them after the
/// first quarter-second rather than trying them one at a time.
///
/// Addresses are tried with their families interleaved (see
/// [`interleaved`]), each attempt bounded by what remains of `timeout`
/// when one is given, and the last failure is the error when every attempt
/// fails before that deadline.
pub(crate) fn connect_any(
    addrs: &[SocketAddr],
    timeout: Option<Duration>,
) -> io::Result<TcpStream> {
    if addrs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "no addresses to connect to",
        ));
    }
    // `TcpStream::connect_timeout` panics on a zero timeout, so the deadline
    // check comes first, here and in every attempt thread below.
    if timeout == Some(Duration::ZERO) {
        return Err(timed_out());
    }
    let ordered = interleaved(addrs);
    if ordered.len() == 1 {
        return connect_one(ordered[0], timeout);
    }

    let deadline = timeout.map(|budget| Instant::now() + budget);
    let (tx, rx) = mpsc::channel::<io::Result<TcpStream>>();
    let mut next = 0_usize;
    let mut in_flight = 0_usize;
    let mut last_error: Option<io::Error> = None;

    // The first attempt starts at once; the next waits for success, failure,
    // or the stagger below.
    match spawn_attempt(tx.clone(), ordered[next], deadline) {
        Ok(()) => {
            next += 1;
            in_flight += 1;
        }
        Err(error) => {
            last_error = Some(error);
            next += 1;
        }
    }

    while in_flight > 0 || next < ordered.len() {
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(timed_out());
        }
        // A failed spawn (or a failure received below with nothing left in
        // flight) starts the next address at once instead of waiting out
        // the stagger for an attempt that is already known to be dead.
        if in_flight == 0 {
            match spawn_attempt(tx.clone(), ordered[next], deadline) {
                Ok(()) => {
                    next += 1;
                    in_flight += 1;
                }
                Err(error) => {
                    last_error = Some(error);
                    next += 1;
                }
            }
            continue;
        }
        let wait = match deadline {
            Some(deadline) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(timed_out());
                }
                remaining.min(STAGGER)
            }
            None => STAGGER,
        };
        match rx.recv_timeout(wait) {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) => {
                in_flight -= 1;
                last_error = Some(error);
                if next < ordered.len() {
                    match spawn_attempt(tx.clone(), ordered[next], deadline) {
                        Ok(()) => {
                            next += 1;
                            in_flight += 1;
                        }
                        Err(error) => {
                            last_error = Some(error);
                            next += 1;
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                    return Err(timed_out());
                }
                if next < ordered.len() {
                    match spawn_attempt(tx.clone(), ordered[next], deadline) {
                        Ok(()) => {
                            next += 1;
                            in_flight += 1;
                        }
                        Err(error) => {
                            last_error = Some(error);
                            next += 1;
                        }
                    }
                }
            }
            // Every attempt thread has sent its result and gone; the ones
            // still queued were received above, so nothing more can arrive.
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    Err(last_error.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "no addresses to connect to",
        )
    }))
}

fn timed_out() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "connection timed out")
}

/// One connect attempt on its own thread, so a hanging address only ever
/// holds its own thread: when the race is won elsewhere the channel is
/// dropped, this thread's send fails, and its stream is dropped with it.
fn spawn_attempt(
    tx: mpsc::Sender<io::Result<TcpStream>>,
    addr: SocketAddr,
    deadline: Option<Instant>,
) -> io::Result<()> {
    std::thread::Builder::new().spawn(move || {
        let _ = tx.send(connect_by_deadline(addr, deadline));
    })?;
    Ok(())
}

fn connect_by_deadline(addr: SocketAddr, deadline: Option<Instant>) -> io::Result<TcpStream> {
    match deadline {
        Some(deadline) => {
            let remaining = deadline.saturating_duration_since(Instant::now());
            connect_one(addr, Some(remaining))
        }
        None => connect_one(addr, None),
    }
}

fn connect_one(addr: SocketAddr, timeout: Option<Duration>) -> io::Result<TcpStream> {
    let result = match timeout {
        Some(Duration::ZERO) => return Err(timed_out()),
        Some(timeout) => TcpStream::connect_timeout(&addr, timeout),
        None => TcpStream::connect(addr),
    };
    match result {
        // Some platforms report a connect timeout as WouldBlock; ureq reads
        // both as its connect timeout, so the kind is normalized here.
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
            Err(io::Error::new(io::ErrorKind::TimedOut, error))
        }
        result => result,
    }
}

/// The addresses with duplicates dropped (order kept) and their families
/// interleaved: `[v6a, v6b, v4a, v4b, v6c]` becomes `[v6a, v4a, v6b, v4b,
/// v6c]`. DNS order still chooses the first attempt, but the other family
/// is never more than one stagger behind it, so a dead family-first answer
/// cannot keep the working family out of the budget. One family alone is
/// returned as resolved.
fn interleaved(addrs: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut deduped: Vec<SocketAddr> = Vec::with_capacity(addrs.len());
    for &addr in addrs {
        if !deduped.contains(&addr) {
            deduped.push(addr);
        }
    }
    let v6: Vec<SocketAddr> = deduped
        .iter()
        .copied()
        .filter(|addr| addr.is_ipv6())
        .collect();
    let v4: Vec<SocketAddr> = deduped
        .iter()
        .copied()
        .filter(|addr| addr.is_ipv4())
        .collect();
    let mut result = Vec::with_capacity(deduped.len());
    let (mut six, mut four) = (0_usize, 0_usize);
    let mut take_six = deduped.first().is_some_and(|addr| addr.is_ipv6());
    while six < v6.len() || four < v4.len() {
        if take_six {
            if let Some(&addr) = v6.get(six) {
                result.push(addr);
                six += 1;
            }
        } else if let Some(&addr) = v4.get(four) {
            result.push(addr);
            four += 1;
        }
        take_six = !take_six;
    }
    result
}

/// ureq's TCP connector with racing instead of its geometric budget split:
/// that split gives the first addresses most of the timeout, which is
/// exactly wrong when DNS puts a blackholed family first. Mirrors ureq's
/// `TcpConnector` apart from the connect itself, including its timeout
/// wording, so `net::reason` keeps saying "the connection timed out".
#[derive(Debug)]
pub(crate) struct RacingTcpConnector;

impl<In: Transport> Connector<In> for RacingTcpConnector {
    type Out = Either<In, RacingTransport>;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        if chained.is_some() {
            // The chained connection overrides whatever we were to open
            // here, as in ureq's own connector.
            return Ok(chained.map(Either::A));
        }
        let timeout = details.timeout.not_zero().map(std_duration);
        let addrs: Vec<SocketAddr> = details.addrs.iter().copied().collect();
        let stream = match connect_any(&addrs, timeout) {
            Ok(stream) => stream,
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                return Err(ureq::Error::Timeout(details.timeout.reason));
            }
            Err(error) => return Err(ureq::Error::Io(error)),
        };
        if details.config.no_delay() {
            stream.set_nodelay(true)?;
        }
        let buffers = LazyBuffers::new(
            details.config.input_buffer_size(),
            details.config.output_buffer_size(),
        );
        Ok(Some(Either::B(RacingTransport::new(stream, buffers))))
    }
}

/// A replica of ureq's warn-on-SOCKS connector, which its `DefaultConnector`
/// chains first but which is `pub(crate)` upstream, so our bespoke chains
/// (which replaced that connector) need their own copy to keep its behavior.
/// Voinc builds ureq without the `socks-proxy` feature, and without this
/// warning a SOCKS proxy would be silently ignored and the connection made
/// directly: a proxy from the environment only warns, while one configured
/// by hand panics, exactly as ureq's own connector does.
#[derive(Debug, Default)]
pub(crate) struct WarnOnSocksProxy;

impl<In: Transport> Connector<In> for WarnOnSocksProxy {
    type Out = In;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        // `ProxyProtocol::is_socks` is also crate-private upstream, so the
        // SOCKS variants are matched directly here.
        if chained.is_none()
            && let Some(proxy) = details.config.proxy()
            && matches!(
                proxy.protocol(),
                ureq::ProxyProtocol::Socks4
                    | ureq::ProxyProtocol::Socks4A
                    | ureq::ProxyProtocol::Socks5
                    | ureq::ProxyProtocol::Socks5h
            )
        {
            if proxy.is_from_env() {
                tracing::warn!(
                    "ignoring a SOCKS proxy from the environment: Voinc was built \
                     without SOCKS proxy support"
                );
            } else {
                panic!(
                    "a manually configured SOCKS proxy cannot be used: Voinc was \
                     built without SOCKS proxy support"
                );
            }
        }
        Ok(chained)
    }
}

/// ureq's connect budget as a standard duration, for [`connect_any`].
fn std_duration(timeout: ureq::unversioned::transport::time::Duration) -> Duration {
    Duration::try_from_secs_f64(timeout.as_secs_f64()).unwrap_or(*timeout)
}

fn std_timeout(timeout: NextTimeout) -> Option<Duration> {
    timeout.not_zero().map(std_duration)
}

/// The TCP transport ureq's own carries, over the stream the race won:
/// ureq does not export its `TcpTransport`, so this is the same transport
/// (timeouts applied only when they change, a probe for `is_open`) kept
/// here beside the connector that replaces ureq's.
pub(crate) struct RacingTransport {
    stream: TcpStream,
    buffers: LazyBuffers,
    timeout_read: Option<Duration>,
    timeout_write: Option<Duration>,
}

impl RacingTransport {
    fn new(stream: TcpStream, buffers: LazyBuffers) -> Self {
        Self {
            stream,
            buffers,
            timeout_read: None,
            timeout_write: None,
        }
    }
}

impl fmt::Debug for RacingTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RacingTransport")
            .field("addr", &self.stream.peer_addr().ok())
            .finish()
    }
}

// The goal here is to only cause a syscall to set the timeout if it's necessary.
fn maybe_update_timeout(
    timeout: NextTimeout,
    previous: &mut Option<Duration>,
    stream: &TcpStream,
    set: impl Fn(&TcpStream, Option<Duration>) -> io::Result<()>,
) -> io::Result<()> {
    let current = std_timeout(timeout);
    if current != *previous {
        set(stream, current)?;
        *previous = current;
    }
    Ok(())
}

fn normalize(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::WouldBlock {
        io::Error::new(io::ErrorKind::TimedOut, error)
    } else {
        error
    }
}

impl Transport for RacingTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        maybe_update_timeout(
            timeout,
            &mut self.timeout_write,
            &self.stream,
            TcpStream::set_write_timeout,
        )?;
        let output = &self.buffers.output()[..amount];
        match normalize_result(self.stream.write_all(output)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                Err(ureq::Error::Timeout(timeout.reason))
            }
            Err(error) => Err(error.into()),
        }
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
        maybe_update_timeout(
            timeout,
            &mut self.timeout_read,
            &self.stream,
            TcpStream::set_read_timeout,
        )?;
        let input = self.buffers.input_append_buf();
        let amount = match normalize_result(self.stream.read(input)) {
            Ok(amount) => amount,
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                return Err(ureq::Error::Timeout(timeout.reason));
            }
            Err(error) => return Err(error.into()),
        };
        self.buffers.input_appended(amount);
        Ok(amount > 0)
    }

    fn is_open(&mut self) -> bool {
        probe_tcp_stream(&mut self.stream).unwrap_or(false)
    }
}

fn normalize_result<T>(result: io::Result<T>) -> io::Result<T> {
    result.map_err(normalize)
}

fn probe_tcp_stream(stream: &mut TcpStream) -> io::Result<bool> {
    stream.set_nonblocking(true)?;
    let mut buf = [0];
    match stream.read(&mut buf) {
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
        Ok(_) => {
            // Any bytes read means the server sent some garbage we didn't ask for.
            stream.set_nonblocking(false)?;
            return Ok(false);
        }
        Err(_) => {
            let _ = stream.set_nonblocking(false);
            return Ok(false);
        }
    }
    stream.set_nonblocking(false)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, TcpListener};

    use super::*;

    fn addr(text: &str) -> SocketAddr {
        text.parse().unwrap()
    }

    #[test]
    fn interleaved_families_alternate() {
        let v6a = addr("[2001:db8::1]:443");
        let v6b = addr("[2001:db8::2]:443");
        let v6c = addr("[2001:db8::3]:443");
        let v4a = addr("192.0.2.1:443");
        let v4b = addr("192.0.2.2:443");
        assert_eq!(
            interleaved(&[v6a, v6b, v4a, v4b, v6c]),
            [v6a, v4a, v6b, v4b, v6c]
        );
        // The interleaving is inside `interleaved`, duplicates included.
        assert_eq!(interleaved(&[v6a, v6a, v4a]), [v6a, v4a]);
    }

    #[test]
    fn interleaved_single_family_is_unchanged() {
        let v4a = addr("192.0.2.1:443");
        let v4b = addr("192.0.2.2:443");
        assert_eq!(interleaved(&[v4a, v4b]), [v4a, v4b]);
        let v6a = addr("[2001:db8::1]:443");
        let v6b = addr("[2001:db8::2]:443");
        assert_eq!(interleaved(&[v6a, v6b]), [v6a, v6b]);
    }

    #[test]
    fn connect_any_skips_hanging_first_address() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let serving = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let _ = listener.accept();
        });
        // TEST-NET-1 either hangs (the blackhole this guards against) or
        // fails at once, depending on the host's routes; racing must reach
        // the loopback listener either way, well inside the budget.
        let hanging = SocketAddr::from((Ipv4Addr::new(192, 0, 2, 1), serving.port()));
        let started = Instant::now();
        let stream = connect_any(&[hanging, serving], Some(Duration::from_secs(10)))
            .expect("the second address answers while the first hangs");
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "racing took {:?}",
            started.elapsed()
        );
        assert_eq!(stream.peer_addr().unwrap(), serving);
    }

    #[test]
    fn connect_any_all_fail() {
        let closed = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let error = connect_any(&[closed], Some(Duration::from_secs(2)))
            .expect_err("nothing listens on the closed port");
        assert_eq!(error.kind(), io::ErrorKind::ConnectionRefused);
    }

    #[test]
    fn agent_reaches_local_http() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let serving = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            // The request first: its headers end the read, then the one
            // canned answer goes back on this one connection.
            let mut received = Vec::new();
            let mut buf = [0_u8; 1024];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        received.extend_from_slice(&buf[..read]);
                        if received.windows(4).any(|window| window == b"\r\n\r\n") {
                            break;
                        }
                    }
                }
            }
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok");
            let _ = stream.flush();
        });
        let url = format!("http://{serving}/");
        let mut response = crate::net::agent(&url, |config| {
            config.timeout_connect(Some(Duration::from_secs(2)))
        })
        .get(&url)
        .call()
        .expect("the bespoke connector chain reaches the local server");
        assert_eq!(
            response.body_mut().read_to_string().unwrap(),
            "ok",
            "the local server's answer"
        );
        let _ = server.join();
    }
}
