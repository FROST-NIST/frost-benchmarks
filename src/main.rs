use futures::future::join_all;
use tokio::net::TcpStream;

use frost_ed25519 as frost;

const N: u16 = 3;
const T: u16 = 2;

#[tokio::main]
async fn main() {
    let mut args = std::env::args();
    args.next();
    let command = args.next().unwrap();
    if command == "coordinator" {
        coordinator().await;
    } else if command == "party" {
        let key_file = args.next().unwrap();
        let keys = std::fs::read(key_file).unwrap();
        let keys = serde_json::from_slice(&keys).unwrap();
        party(keys).await;
    } else if command == "keygen" {
        // save to temp-keys
        let identifiers = (0..usize::from(N))
            .map(|i| frost::Identifier::derive(&i.to_le_bytes()).unwrap())
            .collect::<Vec<_>>();
        let identifier_list = frost::keys::IdentifierList::Custom(&identifiers);
        let mut rng = rand::rngs::OsRng;
        let (skeys, pkeys) =
            frost::keys::generate_with_dealer(N, T, identifier_list, &mut rng).unwrap();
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
        eprintln!("{} keys written to temp-keys/", N);
    } else {
        eprintln!("Wrong command: {}", command);
    }
}

async fn coordinator() {
    let tcp_listener = tokio::net::TcpListener::bind("127.0.0.1:1337".to_owned())
        .await
        .unwrap();

    let mut parties = Vec::with_capacity(usize::from(T));
    for _ in 0..T {
        let (socket, _) = tcp_listener.accept().await.unwrap();
        parties.push(socket);
    }

    // start the signing once
    join_all(parties.iter_mut().map(|sock| async {
        write_packet(sock, b"sign").await;
    }))
    .await;

    // round 1: collect commitments
    eprintln!("Send commitments");
    let comms = join_all(
        parties
            .iter_mut()
            .map(|sock| async { read_packet(sock).await }),
    )
    .await;
    // make a map for library
    let comms = std::collections::BTreeMap::from_iter(comms.iter().enumerate().map(|(i, comm)| {
        let iden = frost::Identifier::derive(&i.to_le_bytes()).unwrap();
        let comm: frost::round1::SigningCommitments = serde_json::from_slice(&comm).unwrap();
        (iden, comm)
    }));
    // send them to everyone
    eprintln!("Send out commitments");
    let comms_bytes = serde_json::to_vec(&comms).unwrap();
    join_all(parties.iter_mut().map(|sock| async {
        write_packet(sock, &comms_bytes).await;
    }))
    .await;

    // round 2: collect partial signatures for the message
    let message = b"foobar";
    let partial_sigs = join_all(parties.iter_mut().map(|sock| async {
        eprintln!("Send message to party");
        write_packet(sock, message).await;
        eprintln!("Collect partial signature from party");
        read_packet(sock).await
    }))
    .await;
    let partial_sigs = std::collections::BTreeMap::from_iter(
        partial_sigs.into_iter().enumerate().map(|(i, psig)| {
            let iden = frost::Identifier::derive(&i.to_le_bytes()).unwrap();
            let psig: frost::round2::SignatureShare = serde_json::from_slice(&psig).unwrap();
            (iden, psig)
        }),
    );

    let signing_package = frost::SigningPackage::new(comms, message);
    let public_key_package = std::fs::read("temp-keys/public.json").unwrap();
    let public_key_package: frost::keys::PublicKeyPackage =
        serde_json::from_slice(&public_key_package).unwrap();
    let signature = frost::aggregate(&signing_package, &partial_sigs, &public_key_package).unwrap();
    public_key_package
        .verifying_key()
        .verify(message, &signature)
        .unwrap();
    eprintln!("Signature is valid");

    // Collect and show protocol time for each party
    let times = join_all(
        parties
            .iter_mut()
            .map(|sock| async { read_packet(sock).await }),
    )
    .await;
    let time = times
        .into_iter()
        .map(|json| serde_json::from_slice::<std::time::Duration>(&json).unwrap())
        .sum::<std::time::Duration>()
        / u32::from(T);
    eprintln!("Average time: {} microsecs", time.as_micros());

    join_all(parties.iter_mut().map(|sock| async {
        write_packet(sock, b"stop").await;
    }))
    .await;
}

async fn party(key_package: frost::keys::KeyPackage) {
    let mut socket = TcpStream::connect("127.0.0.1:1337".to_owned())
        .await
        .unwrap();

    async fn signing_pipeline(sock: &mut TcpStream, key_package: &frost::keys::KeyPackage) {
        let mut rng = rand::rngs::OsRng;
        // start timer
        let start = std::time::Instant::now();

        // round 1: generate commitment
        let (nonces, commitments) = frost::round1::commit(key_package.signing_share(), &mut rng);
        let data = serde_json::to_vec(&commitments).unwrap();
        eprintln!("Send commitment to coordinator");
        write_packet(sock, &data).await;
        // receive commitments
        eprintln!("Receive commitments from other parties via coordinator");
        let comms = read_packet(sock).await;
        let comms = serde_json::from_slice(&comms).unwrap();

        // round 2: send partial signature for message
        let message = read_packet(sock).await;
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
        } else {
            eprintln!("Got command {:?}", command);
            break;
        }
    }
}

async fn read_packet(socket: &mut TcpStream) -> ByteBuf {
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

type ByteBuf = Vec<u8>;
