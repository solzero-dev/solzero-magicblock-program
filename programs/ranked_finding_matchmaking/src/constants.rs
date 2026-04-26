pub const QUEUE_SEED: &[u8] = b"queue";
pub const TICKET_SEED: &[u8] = b"ticket";
pub const QUEUED_MATCH_SEED: &[u8] = b"queued_match";

pub const MAX_MATCH_PLAYERS: usize = 8;

pub const IX_INIT_QUEUE: u8 = 0;
pub const IX_QUEUE_UPSERT_PLAYER: u8 = 1;
pub const IX_QUEUE_LEAVE_PLAYER: u8 = 2;
pub const IX_QUEUE_MATCH_PLAYERS: u8 = 3;
pub const IX_QUEUE_SETTLE_MATCH: u8 = 4;
