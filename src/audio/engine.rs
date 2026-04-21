use std::fs::File;
use std::io::BufReader;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;
use rodio::{Decoder, Sink, Source};
use super::{Command, Event};

pub struct AudioEngine {
    cmd_rx: Receiver<Command>,
    evt_tx: Sender<Event>,
}

impl AudioEngine {
    pub fn spawn(cmd_rx: Receiver<Command>, evt_tx: Sender<Event>) {
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                let (_stream, handle) = rodio::OutputStream::try_default()
                    .expect("no audio output device found");
                let sink = Sink::try_new(&handle).expect("could not create audio sink");
                AudioEngine { cmd_rx, evt_tx }.run(sink);
            })
            .expect("failed to spawn audio thread");
    }

    fn run(self, sink: Sink) {
        let mut duration    = Duration::ZERO;
        let mut active      = false;
        let mut ended_sent  = false;

        loop {
            while let Ok(cmd) = self.cmd_rx.try_recv() {
                match cmd {
                    Command::Load { path, duration: hint } => {
                        sink.stop();
                        ended_sent = false;
                        match File::open(&path).map(|f| Decoder::new(BufReader::new(f))) {
                            Ok(Ok(src)) => {
                                duration = src.total_duration().unwrap_or(hint);
                                sink.append(src);
                                sink.play();
                                active = true;
                            }
                            _ => {
                                active = false;
                                let _ = self.evt_tx.send(Event::Error(
                                    format!("cannot open: {}", path.display()),
                                ));
                            }
                        }
                    }
                    Command::Pause  => sink.pause(),
                    Command::Resume => sink.play(),
                    Command::Stop   => { sink.stop(); active = false; duration = Duration::ZERO; }
                    Command::Seek(pos) => { let _ = sink.try_seek(pos); }
                    Command::Volume(v) => sink.set_volume(v),
                    Command::Quit   => return,
                }
            }

            if active {
                let pos = sink.get_pos();
                let _ = self.evt_tx.send(Event::Position { pos, duration });

                if sink.empty() && !ended_sent {
                    ended_sent = true;
                    active     = false;
                    let _ = self.evt_tx.send(Event::TrackEnded);
                }
            }

            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
