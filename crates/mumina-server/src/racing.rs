//! One shared lobby. A slow race stream skips intermediate snapshots and never holds
//! the simulation lock while writing. Tracks are sent once per change.
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{SessionId, racing::*};
use mumina_racing::Race;
use std::{sync::Arc, time::Duration};
use tokio::sync::{Mutex, Notify, mpsc, watch};

type Snapshot = (Arc<Track>, Standings);

pub struct Lobby {
    race: Mutex<Race>,
    changed: watch::Sender<Snapshot>,
    start: Notify,
}

impl Lobby {
    pub fn new() -> Self {
        let race = Race::default();
        Self {
            changed: watch::channel((race.track().clone(), race.state().clone())).0,
            race: Mutex::new(race),
            start: Notify::new(),
        }
    }

    fn publish(&self, race: &Race) {
        self.changed
            .send_replace((race.track().clone(), race.state().clone()));
    }

    pub async fn run(self: Arc<Self>) {
        loop {
            self.start.notified().await;
            let mut timer = tokio::time::interval(Duration::from_secs_f64(2. / HZ as f64));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            timer.tick().await;
            loop {
                timer.tick().await;
                let mut race = self.race.lock().await;
                if !matches!(race.state().phase, Phase::Countdown(_) | Phase::Racing) {
                    break;
                }
                race.step();
                race.step();
                self.publish(&race);
            }
        }
    }

    pub async fn serve(
        &self,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
        id: SessionId,
        name: String,
    ) {
        let Ok(Ok(Some(Request::Garage(paint)))) =
            tokio::time::timeout(Duration::from_secs(5), read_cbor_frame(&mut recv)).await
        else {
            return;
        };
        let mut updates = self.changed.subscribe();
        let joined = {
            let mut race = self.race.lock().await;
            let joined = race.join(id, name, paint);
            if joined.is_ok() {
                self.publish(&race);
            }
            joined
        };
        if let Err(e) = joined {
            let _ = write_cbor_frame(&mut send, &Event::Error(e.into())).await;
            return;
        }

        let (errors, mut messages) = mpsc::channel(4);
        let reader = async {
            while let Ok(Some(req)) = read_cbor_frame::<Request>(&mut recv).await {
                let input = matches!(req, Request::Input(_));
                let start = matches!(req, Request::Start);
                let mut race = self.race.lock().await;
                match race.apply(id, req) {
                    Err(e) => {
                        if errors.try_send(e).is_err() {
                            break;
                        }
                    }
                    Ok(()) if !input => {
                        self.publish(&race);
                        if start {
                            self.start.notify_one();
                        }
                    }
                    Ok(()) => {}
                }
            }
        };
        let writer = async {
            let mut last = None;
            loop {
                let event = tokio::select! {
                    Some(e)=messages.recv()=>Event::Error(e.into()),
                    Ok(())=updates.changed()=>{
                        let (track,state)=updates.borrow_and_update().clone();
                        if last.as_ref().is_none_or(|t|!Arc::ptr_eq(t,&track)) {
                            if write_cbor_frame(&mut send,&Event::Circuit((*track).clone())).await.is_err(){break;}
                            last=Some(track);
                        }
                        Event::Update(state)
                    }
                };
                if write_cbor_frame(&mut send, &event).await.is_err() {
                    break;
                }
            }
        };
        // Cancel only on stream termination, never in the middle of a frame during a tick.
        tokio::select! { _=reader=>{}, _=writer=>{} }
        let mut race = self.race.lock().await;
        race.leave(id);
        self.publish(&race);
    }
}

pub async fn library(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: crate::store::ServerStore,
    owner: mumina_protocol::PublicKeyBytes,
) {
    let Ok(Ok(Some(req))) =
        tokio::time::timeout(Duration::from_secs(15), read_cbor_frame(&mut recv)).await
    else {
        return;
    };
    let response = store.tracks(req, owner).await.unwrap_or_else(|e| {
        tracing::warn!(error=%e,"race library operation failed");
        TrackResponse::Error("Circuit library unavailable".into())
    });
    let _ = write_cbor_frame(&mut send, &response).await;
    let _ = send.finish();
}
