use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::constants::{QUEUE_SEED, TICKET_SEED};
use crate::error::RankedFindingMatchmakingError;
use crate::state::queue::QueueState;
use crate::state::ticket::TicketState;
use crate::types::{TICKET_STATUS_LEFT, TICKET_STATUS_QUEUED};

pub fn process_queue_leave_player(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    queue_id: [u8; 16],
    t_ms: u64,
) -> ProgramResult {
    let accounts_iter = &mut accounts.iter();
    let player = next_account_info(accounts_iter)?;
    let queue_ai = next_account_info(accounts_iter)?;
    let ticket_ai = next_account_info(accounts_iter)?;

    if !player.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let (queue_pda, _) = Pubkey::find_program_address(&[QUEUE_SEED, &queue_id], program_id);
    if queue_pda != *queue_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }
    if queue_ai.owner != program_id || queue_ai.data_len() < QueueState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }

    let (ticket_pda, _) =
        Pubkey::find_program_address(&[TICKET_SEED, &queue_id, player.key.as_ref()], program_id);
    if ticket_pda != *ticket_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }
    if ticket_ai.owner != program_id || ticket_ai.data_len() < TicketState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }

    let mut queue = QueueState::unpack(&queue_ai.try_borrow_data()?)?;
    let mut ticket = TicketState::unpack(&ticket_ai.try_borrow_data()?)?;

    if ticket.initialized != 1 || ticket.player != *player.key || ticket.queue_id != queue_id {
        return Err(RankedFindingMatchmakingError::InvalidOwner.into());
    }

    if ticket.status == TICKET_STATUS_QUEUED {
        queue.active_players = queue.active_players.saturating_sub(1);
    }

    ticket.status = TICKET_STATUS_LEFT;
    ticket.updated_at = t_ms;
    ticket.match_id = [0u8; 16];
    ticket.room_id = [0u8; 16];

    queue.updated_at = t_ms;

    ticket.pack(&mut ticket_ai.try_borrow_mut_data()?)?;
    queue.pack(&mut queue_ai.try_borrow_mut_data()?)?;

    msg!(
        "ranked_finding_matchmaking:queue_leave_player queue={:?} player={} active={}",
        queue_id,
        player.key,
        queue.active_players
    );

    Ok(())
}
