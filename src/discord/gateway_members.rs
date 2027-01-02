use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use tokio::sync::{broadcast, watch};
use tracing::warn;
use twilight_gateway::MessageSender;
use twilight_model::gateway::payload::incoming::MemberChunk;

use super::linked_members::{LinkedMembers, MemberRead, ReadEnd, member_requests};

// A read of the linked members gets about one chunk for each 100 of them, so it never falls this far
// behind. If it did, the oldest chunk would be lost, and the read would end early.
const CHUNKS: usize = 64;

// What the gateway loop shares with the role worker, so that the worker can ask the gateway for
// members. What the loop calls never waits, because the shard sends its heartbeats only while it is
// polled.
pub struct GatewayMembers {
    // None while the gateway is not connected. The sender itself does not tell, because twilight
    // keeps a command until the gateway is back.
    sender: watch::Sender<Option<MessageSender>>,
    chunks: broadcast::Sender<MemberChunk>,
    // Never repeats, so a late chunk of an earlier read counts for no later one.
    next_nonce: AtomicU64,
}

impl GatewayMembers {
    pub fn new() -> Self {
        Self {
            sender: watch::Sender::new(None),
            chunks: broadcast::Sender::new(CHUNKS),
            next_nonce: AtomicU64::new(0),
        }
    }

    pub(super) fn connected(&self, sender: MessageSender) {
        self.sender.send_replace(Some(sender));
    }

    pub(super) fn disconnected(&self) {
        self.sender.send_replace(None);
    }

    pub(super) fn hand_over(&self, chunk: MemberChunk) {
        // It fails when no read waits, and then nobody needs the chunk.
        let _ = self.chunks.send(chunk);
    }

    pub(super) async fn read(
        &self,
        server: Option<NonZeroU64>,
        members: &[NonZeroU64],
    ) -> LinkedMembers {
        // Each role sync fails without a server too, and says so.
        let Some(server) = server else {
            return LinkedMembers::default();
        };
        let nonces = self
            .next_nonce
            .fetch_add(members.len() as u64, Ordering::Relaxed);
        let requests = member_requests(server, members, nonces);
        let mut read = MemberRead::new(server, members, &requests, Instant::now());
        let mut chunks = self.chunks.subscribe();
        let mut sender = self.sender.subscribe();
        let current = sender.borrow_and_update().clone();
        if let Some(current) = current {
            for request in &requests {
                // It fails only when the shard is gone, and the wait below sees that.
                let _ = current.command(request);
            }
        }
        loop {
            match read.end(Instant::now()) {
                Some(ReadEnd::Complete) => break,
                Some(ReadEnd::Early { unread }) => {
                    warn!(
                        unread,
                        "the Discord gateway did not send all linked members, so the role sync \
                        reads the others one by one"
                    );
                    break;
                }
                None => {}
            }
            let gone = async {
                let _ = sender.wait_for(Option::is_none).await;
            };
            tokio::select! {
                // The chunks that came before the gateway went away still count.
                biased;
                chunk = chunks.recv() => {
                    if let Ok(chunk) = chunk {
                        read.add(chunk);
                    }
                }
                () = gone => read.gateway_gone(),
                () = tokio::time::sleep_until(read.deadline().into()) => {}
            }
        }
        read.into_members()
    }
}
