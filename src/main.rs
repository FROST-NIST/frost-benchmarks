use std::time::Duration;

use futures::future::join_all;
use tokio::net::TcpStream;

use frost_ed25519 as frost;

#[tokio::main]
async fn main() {
    let mut args = std::env::args();
    args.next();
    let command = args.next().unwrap();
    if command == "coordinator" {
        let t: u16 = args.next().unwrap().parse().unwrap();
        coordinator(t).await;
    } else if command == "party" {
        let key_file = args.next().unwrap();
        let keys = std::fs::read(key_file).unwrap();
        let keys = serde_json::from_slice(&keys).unwrap();
        party(keys).await;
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

async fn coordinator(t: u16) {
    let tcp_listener = tokio::net::TcpListener::bind("127.0.0.1:1337".to_owned())
        .await
        .unwrap();

    async fn signing_pipeline(
        parties: &mut [TcpStream],
        idens: &[frost::Identifier],
        network_delay: Duration,
    ) -> Vec<Duration> {
        let message = b"foobar";

        // start the signing once
        join_all(parties.iter_mut().map(|sock| async {
            write_packet(sock, b"sign").await;
            write_packet(sock, message).await;
        }))
        .await;

        // round 1: collect commitments
        let comms = join_all(
            parties
                .iter_mut()
                .map(|sock| async { read_packet(sock).await }),
        )
        .await;
        // make a map for library
        let comms =
            std::collections::BTreeMap::from_iter(comms.iter().enumerate().map(|(i, comm)| {
                let iden = idens[i];
                let comm: frost::round1::SigningCommitments =
                    serde_json::from_slice(&comm).unwrap();
                (iden, comm)
            }));

        // Simulate network delay
        /*
          |      msg
        0 | P <-------  C
          |     comm
        1 | P  -------> C
          |     comms
        2 | P <-------  C
          |     presig
        3 | P  -------> C
        */
        // A party can only observe its protocol execution from 0 to 3 and
        // doesn't get read receipt on 3. So the only network delays that affect
        // measured protocol execution time are on sends 1 and 2, which go to
        // and from coordinator respectively. Thus network_delay means ping
        // times 2
        tokio::time::sleep(network_delay).await;

        // send the commitments to everyone
        let comms_bytes = serde_json::to_vec(&comms).unwrap();
        join_all(parties.iter_mut().map(|sock| async {
            write_packet(sock, &comms_bytes).await;
        }))
        .await;

        // round 2: collect partial signatures for the message
        let partial_sigs = join_all(
            parties
                .iter_mut()
                .map(|sock| async { read_packet(sock).await }),
        )
        .await;
        let partial_sigs = std::collections::BTreeMap::from_iter(
            partial_sigs.into_iter().enumerate().map(|(i, psig)| {
                let iden = idens[i];
                let psig: frost::round2::SignatureShare = serde_json::from_slice(&psig).unwrap();
                (iden, psig)
            }),
        );

        let signing_package = frost::SigningPackage::new(comms, message);
        let public_key_package = std::fs::read("temp-keys/public.json").unwrap();
        let public_key_package: frost::keys::PublicKeyPackage =
            serde_json::from_slice(&public_key_package).unwrap();
        let signature =
            frost::aggregate(&signing_package, &partial_sigs, &public_key_package).unwrap();
        public_key_package
            .verifying_key()
            .verify(message, &signature)
            .unwrap();
        // signature is valid

        // Collect and show protocol time for each party
        let times = join_all(
            parties
                .iter_mut()
                .map(|sock| async { read_packet(sock).await }),
        )
        .await;
        times
            .into_iter()
            .map(|json| serde_json::from_slice::<Duration>(&json).unwrap())
            .collect()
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

    println!("ping,avg_time");
    for delay in [0, 5, 10, 20, 50, 100, 150, 250, 500, 1000] {
        let network_delay = Duration::from_millis(delay);
        // stupid async, can't map with a captured mutable reference
        let mut times = Vec::new();
        for _ in 0..5 {
            let run_times = signing_pipeline(&mut parties, &idens, network_delay).await;
            let time = run_times.into_iter().sum::<Duration>() / u32::from(t);
            times.push(time);
        }
        let time = times.into_iter().sum::<Duration>() / 5;
        println!("{},{}", delay, time.as_millis());
    }

    join_all(parties.iter_mut().map(|sock| async {
        write_packet(sock, b"stop").await;
    }))
    .await;
}

async fn party(key_package: frost::keys::KeyPackage) {
    let mut socket = TcpStream::connect("127.0.0.1:1337".to_owned())
        .await
        .unwrap();
    let iden = key_package.identifier();
    let iden_bytes = serde_json::to_vec(iden).unwrap();
    write_packet(&mut socket, &iden_bytes).await;

    async fn signing_pipeline(sock: &mut TcpStream, key_package: &frost::keys::KeyPackage) {
        let mut rng = rand::rngs::OsRng;
        // start timer
        let start = std::time::Instant::now();

        // receive message to sign
        let message = read_packet(sock).await;

        // round 1: generate commitment
        let (nonces, commitments) = frost::round1::commit(key_package.signing_share(), &mut rng);
        let data = serde_json::to_vec(&commitments).unwrap();
        write_packet(sock, &data).await;
        // receive commitments
        let comms = read_packet(sock).await;
        let comms = serde_json::from_slice(&comms).unwrap();

        // round 2: send partial signature for message
        let signing_package = frost::SigningPackage::new(comms, &message);
        let psig = frost::round2::sign(&signing_package, &nonces, key_package).unwrap();
        let psig = serde_json::to_vec(&psig).unwrap();
        write_packet(sock, &psig).await;

        // stop timer
        let elapsed = start.elapsed();
        // send to coordinator to aggregate
        let time = serde_json::to_vec(&elapsed).unwrap();
        write_packet(sock, &time).await;
    }

    loop {
        let command = read_packet(&mut socket).await;
        if command == b"sign" {
            signing_pipeline(&mut socket, &key_package).await;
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
    socket.read(&mut size_buf).await.unwrap();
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
