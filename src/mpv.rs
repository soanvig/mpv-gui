use std::io::{self, ErrorKind};
use std::io::{BufRead, BufReader, Error, Result, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug)]
pub enum MpvMsg {
    Pause,
    Play,
    SpeedChanged(f64),
    DurationChanged(f64),
    TimePosChanged(f64),
}

#[derive(Debug)]
pub enum MpvCmd {
    SubscribePause,
    SubscribeSpeed,
    SubscribeDuration,
    SubscribeTimePos,

    LoadFile(PathBuf),
    /// 0.0-100.0 range
    SeekPercent(f64),
    TogglePause,
    AddSpeed(f64),
    Play,
    Quit,
}

pub fn spawn_mpv(
    socket_path: &Path,
) -> (
    thread::JoinHandle<Result<()>>,
    async_channel::Receiver<MpvMsg>,
    async_channel::Sender<MpvCmd>,
) {
    let socket_path = socket_path.to_path_buf();
    let (mpv_msg_sender, mpv_msg_receiver) = async_channel::unbounded::<MpvMsg>();
    let (mpv_cmd_sender, mpv_cmd_receiver) = async_channel::unbounded::<MpvCmd>();

    let thread_handle = thread::spawn(move || -> Result<()> {
        let _ = std::fs::remove_file(&socket_path);

        let socket_path_arg = socket_path.to_str().ok_or_else(|| {
            Error::other(format!(
                "Cannot convert socket path to proper string, {}",
                socket_path.display()
            ))
        })?;

        let mut child = Command::new("mpv")
            .args([
                &format!("--input-ipc-server={socket_path_arg}"),
                "--no-video",
                "--idle",
                "--pause",
                "-af-add=scaletempo=speed=both",
                "-audio-pitch-correction=no",
                // "/home/mortimer/Music/Angelica.opus",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        let stream = wait_for_socket(&mut child, &socket_path)?;

        println!("Connected to socket");

        let (msg_thread, cmd_thread) =
            connect_mpv_channels(stream, mpv_msg_sender, mpv_cmd_receiver)?;

        let status = child.wait()?;
        let _ = std::fs::remove_file(&socket_path);
        println!("mpv exited with: {status}");

        if let Err(err) = msg_thread.join() {
            eprintln!("msg_thread panicked: {err:?}");
        }
        if let Err(err) = cmd_thread.join() {
            eprintln!("cmd_thread panicked: {err:?}");
        }

        Ok(())
    });

    mpv_cmd_sender
        .send_blocking(MpvCmd::SubscribePause)
        .expect("Cannot send initial message: SubscribePos");

    mpv_cmd_sender
        .send_blocking(MpvCmd::SubscribeSpeed)
        .expect("Cannot send initial message: SubscribeSpeed");

    mpv_cmd_sender
        .send_blocking(MpvCmd::SubscribeDuration)
        .expect("Cannot send initial message: SubscribeDuration");

    mpv_cmd_sender
        .send_blocking(MpvCmd::SubscribeTimePos)
        .expect("Cannot send initial message: SubscribeTimePos");

    (thread_handle, mpv_msg_receiver, mpv_cmd_sender)
}

fn connect_mpv_channels(
    stream: UnixStream,
    msg_tx: async_channel::Sender<MpvMsg>,
    cmd_rx: async_channel::Receiver<MpvCmd>,
) -> Result<(thread::JoinHandle<()>, thread::JoinHandle<()>)> {
    let mut writer = stream.try_clone()?;
    let reader = BufReader::new(stream);

    let msg_thread = thread::spawn(move || {
        // msg_thread kills on its own, because it's driven by the UnixSocket. It doesn't apply to CmdThread
        for line in reader.lines().map_while(Result::ok) {
            let msg = line.trim();

            if msg.is_empty() {
                continue;
            }

            if let Some(msg) = mpv_internal_to_mpv_msg(msg) {
                if let Err(err) = msg_tx.send_blocking(msg) {
                    eprintln!("Cannot send mpv message to channel due to error: {err}");
                    // @todo should we close mpv?
                    // let _ = writeln!(writer, r#"{{"command":["quit"]}}"#);
                    // let _ = writer.flush();
                    break;
                }
            }
        }
    });

    let cmd_thread = thread::spawn(move || {
        // CmdThread requires explicit handling of MpvCmd::Quit to make sure that it properly closes everything - relying on refcount is too hard
        while let Ok(cmd) = cmd_rx.recv_blocking() {
            let is_quit = matches!(cmd, MpvCmd::Quit);
            let cmd = mpv_cmd_to_mpv_internal(cmd);
            let write_result = writeln!(writer, "{}", cmd);
            let flush_result = writer.flush();

            if write_result.is_err() || flush_result.is_err() {
                eprintln!("Error when writing to IPC");
                break;
            }

            if is_quit {
                break;
            }
        }

        let _ = writer.shutdown(std::net::Shutdown::Write); // force shutdown to avoid cmd thread blocking anything
    });

    Ok((msg_thread, cmd_thread))
}

fn mpv_cmd_to_mpv_internal(cmd: MpvCmd) -> String {
    let payload = match cmd {
        MpvCmd::SubscribePause => {
            serde_json::json!({ "command": ["observe_property", 1, "pause" ]})
        }
        MpvCmd::SubscribeSpeed => {
            serde_json::json!({ "command": ["observe_property", 1, "speed" ]})
        }
        MpvCmd::SubscribeDuration => {
            serde_json::json!({ "command": ["observe_property", 1, "duration" ]})
        }
        MpvCmd::SubscribeTimePos => {
            serde_json::json!({ "command": ["observe_property", 1, "time-pos" ]})
        }
        MpvCmd::TogglePause => serde_json::json!({"command": ["cycle", "pause"]}),
        MpvCmd::LoadFile(path) => {
            let path = path
                .to_str()
                .expect(&format!("Cannot parse path: {}", path.display()));
            serde_json::json!({"command": ["loadfile", path]})
        }
        MpvCmd::SeekPercent(percentage) => serde_json::json!({"command": ["seek", percentage, "absolute-percent"]}),
        MpvCmd::Play => serde_json::json!({"command": ["set_property", "pause", false]}),
        MpvCmd::AddSpeed(speed) => serde_json::json!({"command": ["add", "speed", speed]}),
        MpvCmd::Quit => serde_json::json!({"command":["quit"]}),
    };

    payload.to_string()
}

fn mpv_internal_to_mpv_msg(raw: &str) -> Option<MpvMsg> {
    match serde_json::from_str::<MpvInternalMsg>(raw).ok()? {
        MpvInternalMsg::PropertyChange(ev) if ev.event == "property-change" => {
            match ev.name.as_str() {
                "pause" => {
                    let val = ev.data.as_bool()?;
                    if val == true {
                        Some(MpvMsg::Pause)
                    } else {
                        Some(MpvMsg::Play)
                    }
                },
                "speed" => {
                    let val = ev.data.as_f64()?;
                    Some(MpvMsg::SpeedChanged(val))
                },
                "duration" => {
                    let val = ev.data.as_f64()?;
                    Some(MpvMsg::DurationChanged(val))
                },
                "time-pos" => {
                    let val = ev.data.as_f64()?;
                    Some(MpvMsg::TimePosChanged(val))
                }
                _ => None,
            }
        }
        MpvInternalMsg::Reply(reply) => {
            if reply.error != "success" {
                eprintln!(
                    "mpv command error (req {:?}): {}",
                    reply.request_id, reply.error
                );
            }
            None
        }
        _ => {
            dbg!("Unknown message {}", raw);
            None
        }
    }
}

fn wait_for_socket(child: &mut Child, socket_path: &Path) -> Result<UnixStream> {
    let timeout = Duration::from_secs(10);
    let deadline = Instant::now() + timeout;

    loop {
        match UnixStream::connect(socket_path) {
            Ok(stream) => return Ok(stream),
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) => {}
            Err(err) => return Err(err),
        }

        if let Some(status) = child.try_wait()? {
            return Err(io::Error::new(
                ErrorKind::BrokenPipe,
                format!("mpv exited before creating socket ({status})"),
            ));
        }

        if Instant::now() >= deadline {
            return Err(io::Error::new(
                ErrorKind::TimedOut,
                format!(
                    "timed out waiting for mpv socket at {}",
                    socket_path.display()
                ),
            ));
        }

        thread::sleep(Duration::from_millis(25));
    }
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum MpvInternalMsg {
    PropertyChange(PropertyChangeEvent),
    Reply(CommandReply),
}

#[derive(serde::Deserialize, Debug)]
struct PropertyChangeEvent {
    pub event: String, // "property-change"
    // pub id: Option<u64>,
    pub name: String,
    #[serde(default)]
    pub data: serde_json::Value,
}

#[derive(serde::Deserialize)]
struct CommandReply {
    #[serde(default)]
    pub request_id: Option<u64>,
    pub error: String, // "success" or mpv error string
    // #[serde(default)]
    // pub data: serde_json::Value,
}
