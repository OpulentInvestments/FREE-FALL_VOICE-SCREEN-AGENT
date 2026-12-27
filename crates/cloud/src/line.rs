//! A line to another computer: with encryption, or without it at home. Each wait has an end, and somebody else can cut it at any time.

use rustls::{ClientConfig, ClientConnection, StreamOwned, pki_types::ServerName};
use rustls_platform_verifier::ConfigVerifierExt;
use std::{
    cell::Cell,
    io::{self, ErrorKind, Read, Write},
    net::{Shutdown, TcpStream, ToSocketAddrs},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// A socket that never waits for longer than it is told. With the time-outs of Windows itself something may get lost.
struct Timed {
    socket: TcpStream,
    wait: Cell<Duration>,
    cut: Arc<AtomicBool>,
}

/// So long nobody who waits hears that the line was cut.
const DEAF: Duration = Duration::from_millis(40);

impl Timed {
    fn until<T>(&self, write: bool, mut act: impl FnMut() -> io::Result<T>) -> io::Result<T> {
        let end = Instant::now() + self.wait.get();
        loop {
            match act() {
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                other => return other,
            }
            loop {
                if self.cut.load(Ordering::SeqCst) {
                    return Err(ErrorKind::ConnectionAborted.into());
                }
                let left = end.saturating_duration_since(Instant::now());
                if ready(&self.socket, write, left.min(DEAF))? {
                    break;
                }
                if left <= DEAF {
                    return Err(ErrorKind::TimedOut.into());
                }
            }
        }
    }
}

impl Read for Timed {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        self.until(false, || (&self.socket).read(to))
    }
}

impl Write for Timed {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.until(true, || (&self.socket).write(from))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Whether something can be read or written within this time.
#[cfg(windows)]
fn ready(socket: &TcpStream, write: bool, wait: Duration) -> io::Result<bool> {
    use std::os::windows::io::AsRawSocket;
    use windows::Win32::Networking::WinSock::{
        POLLRDNORM, POLLWRNORM, SOCKET, WSAGetLastError, WSAPOLLFD, WSAPoll,
    };
    let mut one = [WSAPOLLFD {
        fd: SOCKET(socket.as_raw_socket() as usize),
        events: if write { POLLWRNORM } else { POLLRDNORM },
        revents: Default::default(),
    }];
    let wait = wait.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
    // SAFETY: the list lives until the call is over, and the socket is open.
    match unsafe { WSAPoll(one.as_mut_ptr(), 1, wait) } {
        0 => Ok(false),
        many if many > 0 => Ok(true), // also when it was hung up: reading tells that
        _ => Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }.0)),
    }
}

#[cfg(unix)]
fn ready(socket: &TcpStream, write: bool, wait: Duration) -> io::Result<bool> {
    use std::os::fd::AsRawFd;
    let mut one = libc::pollfd {
        fd: socket.as_raw_fd(),
        events: if write { libc::POLLOUT } else { libc::POLLIN },
        revents: 0,
    };
    let wait = wait.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
    // SAFETY: the one entry lives until the call is over, and the socket is open.
    match unsafe { libc::poll(&mut one, 1, wait) } {
        0 => Ok(false),
        many if many > 0 => Ok(true),
        _ => Err(io::Error::last_os_error()),
    }
}

enum Stream {
    Plain(Timed),
    Secure(Box<StreamOwned<ClientConnection, Timed>>),
}

/// Cuts a line from another thread. Whoever reads from it hears that at once.
pub struct Scissors(TcpStream, Arc<AtomicBool>);

/// Looks whether something comes, without taking it, while somebody else may write.
pub struct Watch(TcpStream);

impl Watch {
    /// Whether something has come within this time, or the line has ended.
    pub fn comes(&self, wait: Duration) -> io::Result<bool> {
        ready(&self.0, false, wait)
    }
}

impl Scissors {
    pub fn cut(&self) {
        self.1.store(true, Ordering::SeqCst);
        _ = self.0.shutdown(Shutdown::Both);
    }
}

pub struct Line {
    stream: Stream,
    /// What has come and was not taken yet.
    pub(crate) rest: Vec<u8>,
}

/// Certificates are checked by the system, as for a browser.
fn secure() -> io::Result<Arc<ClientConfig>> {
    static ONE: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    if let Some(one) = ONE.get() {
        return Ok(one.clone());
    }
    // The other one that rustls has needs an assembler to be built
    #[expect(deprecated)]
    let ring = rustls::crypto::ring::default_provider();
    _ = ring.install_default();
    let made = ClientConfig::with_platform_verifier().map_err(io::Error::other)?;
    Ok(ONE.get_or_init(|| Arc::new(made)).clone())
}

/// “example.com”, “127.0.0.1:8080”, “[::1]:80”
fn parts(host: &str, usual: u16) -> io::Result<(String, u16)> {
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') || name.ends_with(']') => {
            let port = port
                .parse()
                .map_err(|_| io::Error::from(ErrorKind::InvalidInput))?;
            (name, port)
        }
        _ => (host, usual),
    };
    Ok((name.trim_matches(['[', ']']).to_owned(), port))
}

impl Line {
    /// `host`: with its port, when that is no usual one.
    pub fn connect(host: &str, encrypted: bool, wait: Duration) -> io::Result<Line> {
        Line::connect_at(None, host, encrypted, wait)
    }

    /// The same straight to an address that is known already. Who is there has to prove that it is `host` in any case.
    pub fn connect_at(
        address: Option<&str>,
        host: &str,
        encrypted: bool,
        wait: Duration,
    ) -> io::Result<Line> {
        let (name, port) = parts(host, if encrypted { 443 } else { 80 })?;
        let places = (address.unwrap_or(&name), port)
            .to_socket_addrs()
            .map_err(|error| io::Error::new(ErrorKind::NotFound, error))?;
        let mut last = io::Error::from(ErrorKind::NotFound);
        let mut found = None;
        for place in places {
            match TcpStream::connect_timeout(&place, wait) {
                Ok(socket) => {
                    found = Some(socket);
                    break;
                }
                Err(error) => last = error,
            }
        }
        let socket = found.ok_or(last)?;
        socket.set_nodelay(true)?;
        socket.set_nonblocking(true)?;
        let mut timed = Timed {
            socket,
            wait: Cell::new(wait),
            cut: Arc::default(),
        };
        let stream = if encrypted {
            let server = ServerName::try_from(name).map_err(io::Error::other)?;
            let mut talk = ClientConnection::new(secure()?, server).map_err(io::Error::other)?;
            // The greeting belongs to connecting: so it is over when somebody begins to speak
            while talk.is_handshaking() {
                talk.complete_io(&mut timed)?;
            }
            Stream::Secure(Box::new(StreamOwned::new(talk, timed)))
        } else {
            Stream::Plain(timed)
        };
        Ok(Line {
            stream,
            rest: Vec::new(),
        })
    }

    fn timed(&self) -> &Timed {
        match &self.stream {
            Stream::Plain(one) => one,
            Stream::Secure(one) => &one.sock,
        }
    }

    pub fn scissors(&self) -> io::Result<Scissors> {
        Ok(Scissors(
            self.timed().socket.try_clone()?,
            self.timed().cut.clone(),
        ))
    }

    pub fn watch(&self) -> io::Result<Watch> {
        Ok(Watch(self.timed().socket.try_clone()?))
    }

    /// From now on nothing is waited for longer than this.
    pub fn set_wait(&self, wait: Duration) {
        self.timed().wait.set(wait);
    }

    pub fn wait(&self) -> Duration {
        self.timed().wait.get()
    }

    pub fn send(&mut self, data: &[u8]) -> io::Result<()> {
        match &mut self.stream {
            Stream::Plain(one) => one.write_all(data),
            Stream::Secure(one) => {
                one.write_all(data)?;
                one.flush()
            }
        }
    }

    /// Wait for more, and put it to the rest. An error when the other side has hung up.
    pub fn more(&mut self) -> io::Result<()> {
        let mut some = [0u8; 16384];
        let many = match &mut self.stream {
            Stream::Plain(one) => one.read(&mut some)?,
            Stream::Secure(one) => match one.read(&mut some) {
                Ok(many) => many,
                Err(error) if error.kind() == ErrorKind::UnexpectedEof => 0,
                Err(error) => return Err(error),
            },
        };
        if many == 0 {
            return Err(ErrorKind::ConnectionReset.into());
        }
        self.rest.extend_from_slice(&some[..many]);
        Ok(())
    }

    /// Take away so many bytes from the rest.
    pub(crate) fn take(&mut self, many: usize) -> Vec<u8> {
        let after = self.rest.split_off(many);
        std::mem::replace(&mut self.rest, after)
    }

    /// Up to the end of a line, without it.
    pub(crate) fn line(&mut self, most: usize) -> io::Result<Vec<u8>> {
        let mut from = 0;
        loop {
            if let Some(at) = self.rest[from..].iter().position(|one| *one == b'\n') {
                let mut line = self.take(from + at + 1);
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                return Ok(line);
            }
            from = self.rest.len();
            if from > most {
                return Err(ErrorKind::InvalidData.into());
            }
            self.more()?;
        }
    }
}

/// Whether an address could not be found at all.
pub(crate) fn unknown(error: &io::Error) -> bool {
    error.kind() == ErrorKind::NotFound
}

/// Whether the other side could not prove who it is.
pub(crate) fn untrusted(error: &io::Error) -> bool {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|one| matches!(one, rustls::Error::InvalidCertificate(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_have_ports() {
        let of = |host| parts(host, 443).map_err(|error| error.kind());
        assert_eq!(of("example.com"), Ok(("example.com".into(), 443)));
        assert_eq!(of("127.0.0.1:8080"), Ok(("127.0.0.1".into(), 8080)));
        assert_eq!(of("[::1]:80"), Ok(("::1".into(), 80)));
        assert_eq!(of("[::1]"), Ok(("::1".into(), 443)));
        assert_eq!(of("example.com:x"), Err(ErrorKind::InvalidInput));
    }
}
