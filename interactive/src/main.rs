use std::{sync::atomic::Ordering, time::Duration};

use futures::future::join_all;
use tokio::net::TcpStream;

use frost_ed25519 as frost;

#[tokio::main]
async fn main() {
    let mut args = std::env::args();
    args.next();
    let command = args.next().unwrap();
    if command == "coordinator" {
        let measurement = args.next().unwrap();
        let t: u16 = args.next().unwrap().parse().unwrap();
        coordinator(t, measurement).await;
    } else if command == "party" {
        let key_file = args.next().unwrap();
        let deviate = args.next().map(|s| s == "--deviate").unwrap_or(false);
        let keys = std::fs::read(key_file).unwrap();
        let keys = serde_json::from_slice(&keys).unwrap();
        party(keys, deviate).await;
    } else if command == "keygen" {
        let n: u16 = args.next().unwrap().parse().unwrap();
        let t: u16 = args.next().unwrap().parse().unwrap();
        // save to temp-keys
        let identifiers = (0..usize::from(n))
            .map(|i| frost::Identifier::derive(&i.to_le_bytes()).unwrap())
            .collect::<Vec<_>>();
        let identifier_list = frost::keys::IdentifierList::Custom(&identifiers);
        let mut rng = rand::rngs::OsRng;
        let (skeys, pkeys) =
            frost::keys::generate_with_dealer(n, t, identifier_list, &mut rng).unwrap();
        // arrange them in index order (we obtained ids from indexes by hashing)
        let skeys = identifiers.iter().map(|id| (id, &skeys[id]));

        let pkeys = serde_json::to_string_pretty(&pkeys).unwrap();
        let _ = std::fs::create_dir("temp-keys");
        std::fs::write("temp-keys/public.json", pkeys).unwrap();
        for (i, key) in skeys.enumerate() {
            let key = key.1;
            let package = frost::keys::KeyPackage::try_from(key.clone()).unwrap();
            let package = serde_json::to_string_pretty(&package).unwrap();
            let filename = format!("temp-keys/private-{}.json", i);
            std::fs::write(&filename, package).unwrap()
        }
        eprintln!("{} keys written to temp-keys/", n);
    } else {
        eprintln!("Wrong command: {}", command);
    }
}

async fn coordinator(t: u16, measurement: String) {
    let tcp_listener = tokio::net::TcpListener::bind("127.0.0.1:1337".to_owned())
        .await
        .unwrap();

    async fn signing_pipeline(
        parties: &mut [TcpStream],
        idens: &[frost::Identifier],
        delay: Duration,
    ) -> AllStats {
        let start = std::time::Instant::now();

        // start the signing once
        join_all(parties.iter_mut().map(|sock| async {
            // write the first one without delay, as if the two packets make up
            // one command to start signing (it could be made into a command
            // with an argument instead of two packets, but that requires some
            // parsing)
            write_packet(sock, b"sign").await;
            let party_delay = serde_json::to_vec(&delay).unwrap();
            write_packet_with_delay(sock, &party_delay, delay).await;
        }))
        .await;

        // round 1: collect commitments
        let comms = join_all(parties.iter_mut().map(read_packet)).await;
        // make a map for library
        let comms =
            std::collections::BTreeMap::from_iter(comms.iter().enumerate().map(|(i, comm)| {
                let iden = idens[i];
                let comm: frost::round1::SigningCommitments =
                    serde_json::from_slice(&comm).unwrap();
                (iden, comm)
            }));
        let message = b"foobar";
        let comms_and_message = (comms, message);

        // send the commitments to everyone
        let comms_bytes = serde_json::to_vec(&comms_and_message).unwrap();
        join_all(
            parties
                .iter_mut()
                .map(|sock| write_packet_with_delay(sock, &comms_bytes, delay)),
        )
        .await;

        // round 2: collect partial signatures for the message
        let partial_sigs = join_all(parties.iter_mut().map(read_packet)).await;
        let partial_sigs = std::collections::BTreeMap::from_iter(
            partial_sigs.into_iter().enumerate().map(|(i, psig)| {
                let iden = idens[i];
                let psig: frost::round2::SignatureShare = serde_json::from_slice(&psig).unwrap();
                (iden, psig)
            }),
        );

        let comms = comms_and_message.0;
        let signing_package = frost::SigningPackage::new(comms, message);
        let public_key_package = std::fs::read("temp-keys/public.json").unwrap();
        let public_key_package: frost::keys::PublicKeyPackage =
            serde_json::from_slice(&public_key_package).unwrap();
        let mb_signature = frost_core::aggregate_custom(
            &signing_package,
            &partial_sigs,
            &public_key_package,
            frost_core::CheaterDetection::AllCheaters,
        );
        match mb_signature {
            Ok(signature) => public_key_package
                .verifying_key()
                .verify(message, &signature)
                .unwrap(),
            Err(frost::Error::InvalidSignatureShare { .. }) => (), // Invalid signature because of deviation
            Err(e) => panic!("can't reconstruct signature: {e}"),
        }
        // signature done

        let coordinator_time = start.elapsed();

        let all_stats: Vec<PartyStats> = join_all(
            parties
                .iter_mut()
                .map(|sock| async { serde_json::from_slice(&read_packet(sock).await).unwrap() }),
        )
        .await;
        AllStats {
            party_times: all_stats.iter().map(|s| s.time_taken).collect(),
            coordinator_time: vec![coordinator_time],
            party_memories: all_stats.iter().map(|s| s.max_allocated).collect(),
            sizes_sent: all_stats.iter().map(|s| s.total_sent).collect(),
            sizes_recvd: all_stats.iter().map(|s| s.total_received).collect(),
        }
    }

    let mut parties = Vec::with_capacity(usize::from(t));
    let mut idens = Vec::with_capacity(usize::from(t));
    for _ in 0..t {
        let (mut socket, _) = tcp_listener.accept().await.unwrap();
        let iden = read_packet(&mut socket).await;
        let iden = serde_json::from_slice(&iden).unwrap();
        parties.push(socket);
        idens.push(iden);
    }

    if measurement == "party-delay" || measurement == "coord-delay" {
        println!("ping,avg_time,standard_deviation");
    } else if measurement == "transfer" || measurement == "memory" {
        // don't print header, it's multi shot to single csv
    } else {
        panic!("Unknown measurement: {}", measurement)
    }

    let network_delays: &[u64] = if measurement == "party-delay" || measurement == "coord-delay" {
        &[0, 5, 10, 20, 50, 100, 150, 250, 500, 1000]
    } else {
        &[0]
    };

    for delay in network_delays {
        let network_delay = Duration::from_millis(*delay);
        // stupid async, can't map with a captured mutable reference
        let mut all_measurements = AllStats::default();
        for _ in 0..5 {
            let stat = signing_pipeline(&mut parties, &idens, network_delay).await;
            all_measurements.update(stat);
        }
        if measurement == "party-delay" {
            let party_times = all_measurements
                .party_times
                .into_iter()
                .map(|m| m.as_millis() as usize)
                .collect();
            let (avg, stddev) = compute_stats(party_times);
            println!("{},{},{}", delay, avg, stddev);
        } else if measurement == "coord-delay" {
            let coord_times = all_measurements
                .coordinator_time
                .into_iter()
                .map(|m| m.as_millis() as usize)
                .collect();
            let (avg, stddev) = compute_stats(coord_times);
            println!("{},{},{}", delay, avg, stddev);
        } else if measurement == "transfer" {
            let (recvd_avg, recvd_stddev) = compute_stats(all_measurements.sizes_recvd);
            let (sent_avg, sent_stddev) = compute_stats(all_measurements.sizes_sent);
            println!(
                "{},{},{},{},{}",
                t, recvd_avg, recvd_stddev, sent_avg, sent_stddev
            );
        } else if measurement == "memory" {
            let (avg, stddev) = compute_stats(all_measurements.party_memories);
            println!("{},{},{}", t, avg, stddev);
        }
    }

    join_all(parties.iter_mut().map(|sock| write_packet(sock, b"stop"))).await;
}

#[derive(Default)]
struct AllStats {
    party_times: Vec<Duration>,
    coordinator_time: Vec<Duration>,
    sizes_sent: Vec<usize>,
    sizes_recvd: Vec<usize>,
    party_memories: Vec<usize>,
}

impl AllStats {
    fn update(&mut self, other: Self) {
        self.party_times.extend(other.party_times);
        self.coordinator_time.extend(other.coordinator_time);
        self.sizes_sent.extend(other.sizes_sent);
        self.sizes_recvd.extend(other.sizes_recvd);
        self.party_memories.extend(other.party_memories);
    }
}

fn compute_stats(measurements: Vec<usize>) -> (usize, f64) {
    let len = measurements.len();
    let avg = measurements.iter().sum::<usize>() / len;
    let square = |x| x * x;
    let diff = |a, b| if a > b { a - b } else { b - a };
    let variance = measurements
        .into_iter()
        .map(|m| square(diff(m, avg)))
        .sum::<usize>()
        / len;
    let stddev = (variance as f64).sqrt();
    (avg, stddev)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PartyStats {
    time_taken: Duration,
    total_allocated: usize,
    current_allocated: usize,
    max_allocated: usize,
    total_received: usize,
    total_sent: usize,
}

async fn party(key_package: frost::keys::KeyPackage, deviate: bool) {
    let mut socket = TcpStream::connect("127.0.0.1:1337".to_owned())
        .await
        .unwrap();
    let iden = key_package.identifier();
    let iden_bytes = serde_json::to_vec(iden).unwrap();
    write_packet(&mut socket, &iden_bytes).await;

    async fn signing_pipeline(
        sock: &mut TcpStream,
        key_package: &frost::keys::KeyPackage,
        deviate: bool,
        delay: Duration,
    ) {
        /*
          |        comm
        1 | P  ------------> C
          |     msg, comms
        2 | P <------------  C
          |        presig
        3 | P  ------------> C
        */

        let mut rng = rand::rngs::OsRng;

        let mut size_sent = 0;
        let mut size_recvd = 0;
        let start = std::time::Instant::now();

        // round 1: generate commitment
        let (nonces, commitments) = frost::round1::commit(key_package.signing_share(), &mut rng);
        let data = serde_json::to_vec(&commitments).unwrap();
        write_packet_with_delay(sock, &data, delay).await;
        size_sent += data.len();
        drop(data);
        // receive commitments
        let comms_and_message = read_packet(sock).await;
        size_recvd += comms_and_message.len();
        let (mut comms, message): (std::collections::BTreeMap<_, _>, Vec<u8>) =
            serde_json::from_slice(&comms_and_message).unwrap();

        // round 2: send partial signature for message
        let nonces = if deviate {
            // generate a share unrelated to commitment for deviation
            let r =
                frost_ed25519::round1::SigningNonces::new(key_package.signing_share(), &mut rng);
            // put its commitment into our signing package to prevent a library
            // error when signing
            *comms.get_mut(key_package.identifier()).unwrap() = r.commitments().clone();
            r
        } else {
            nonces
        };
        let signing_package = frost::SigningPackage::new(comms, &message);
        let psig = frost::round2::sign(&signing_package, &nonces, key_package).unwrap();
        let time_taken = start.elapsed();
        // Protocol done, the output is a partial signature on each node

        let psig = serde_json::to_vec(&psig).unwrap();
        write_packet_with_delay(sock, &psig, delay).await;
        size_sent += psig.len();

        drop(psig);
        drop(signing_package);
        drop(nonces);

        let alloc_stats = COUNTING.stats();
        let stats = PartyStats {
            time_taken,
            total_allocated: alloc_stats.0,
            current_allocated: alloc_stats.1,
            max_allocated: alloc_stats.2,
            total_received: size_recvd,
            total_sent: size_sent,
        };
        let stats = serde_json::to_vec(&stats).unwrap();
        // write without delay since the stats are not part of the protocol
        write_packet(sock, &stats).await;
    }

    loop {
        let command = read_packet(&mut socket).await;
        if command == b"sign" {
            let delay = read_packet(&mut socket).await;
            let delay = serde_json::from_slice(&delay).unwrap();
            signing_pipeline(&mut socket, &key_package, deviate, delay).await;
        } else if command == b"stop" {
            break;
        } else {
            eprintln!("Got unknown command {:?}", command);
            break;
        }
    }
}

async fn read_packet(socket: &mut TcpStream) -> Vec<u8> {
    use tokio::io::AsyncReadExt;
    let mut size_buf = [0u8; 4];
    socket.read_exact(&mut size_buf).await.unwrap();
    let size = usize::try_from(u32::from_le_bytes(size_buf)).unwrap();

    let mut buf = Vec::new();
    buf.resize(size, 0);
    socket.read_exact(&mut buf).await.unwrap();

    buf
}

async fn write_packet(socket: &mut TcpStream, data: &[u8]) {
    use tokio::io::AsyncWriteExt;
    let size = u32::try_from(data.len()).unwrap();
    socket.write_all(&size.to_le_bytes()).await.unwrap();
    socket.write_all(data).await.unwrap();
}

async fn write_packet_with_delay(socket: &mut TcpStream, data: &[u8], ping: Duration) {
    tokio::time::sleep(ping).await;
    write_packet(socket, data).await;
}

struct CountingAlloc {
    inner: std::alloc::System,
    total_allocated: std::sync::atomic::AtomicUsize,
    current_allocated: std::sync::atomic::AtomicUsize,
    max_allocated: std::sync::atomic::AtomicUsize,
}

impl CountingAlloc {
    const fn new() -> Self {
        Self {
            inner: std::alloc::System,
            total_allocated: std::sync::atomic::AtomicUsize::new(0),
            current_allocated: std::sync::atomic::AtomicUsize::new(0),
            max_allocated: std::sync::atomic::AtomicUsize::new(0),
        }
    }
    fn on_alloc(&self, size: usize) {
        self.total_allocated.fetch_add(size, Ordering::Relaxed);
        let old = self.current_allocated.fetch_add(size, Ordering::AcqRel);
        let current = old + size;
        self.max_allocated.fetch_max(current, Ordering::Release);
    }
    fn stats(&self) -> (usize, usize, usize) {
        (
            self.total_allocated.load(Ordering::Relaxed),
            self.current_allocated.load(Ordering::Relaxed),
            self.max_allocated.load(Ordering::Relaxed),
        )
    }
}

unsafe impl std::alloc::GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        self.on_alloc(layout.size());

        self.inner.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        self.current_allocated
            .fetch_sub(layout.size(), Ordering::Relaxed);
        self.inner.dealloc(ptr, layout)
    }

    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        self.on_alloc(layout.size());
        self.inner.alloc_zeroed(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new_size: usize) -> *mut u8 {
        self.current_allocated
            .fetch_sub(layout.size(), Ordering::Relaxed);
        self.on_alloc(new_size);
        self.inner.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static COUNTING: CountingAlloc = CountingAlloc::new();
