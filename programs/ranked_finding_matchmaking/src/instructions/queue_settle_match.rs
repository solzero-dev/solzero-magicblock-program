use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::constants::{QUEUED_MATCH_SEED, QUEUE_SEED, TICKET_SEED};
use crate::error::RankedFindingMatchmakingError;
use crate::state::queue::QueueState;
use crate::state::queued_match::QueuedMatchState;
use crate::state::ticket::TicketState;
use crate::types::{
    QUEUED_MATCH_STATUS_CANCELED, QUEUED_MATCH_STATUS_COMMITTED, QUEUED_MATCH_STATUS_PENDING,
    SETTLE_ACTION_CANCEL, SETTLE_ACTION_COMMIT, TICKET_STATUS_LEFT, TICKET_STATUS_MATCHED,
    TICKET_STATUS_QUEUED,
};

pub fn process_queue_settle_match(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    queue_id: [u8; 16],
    match_id: [u8; 16],
    action: u8,
    t_ms: u64,
) -> ProgramResult {
    if action != SETTLE_ACTION_COMMIT && action != SETTLE_ACTION_CANCEL {
        return Err(RankedFindingMatchmakingError::InvalidInstruction.into());
    }

    let accounts_iter = &mut accounts.iter();
    let caller = next_account_info(accounts_iter)?;
    let queue_ai = next_account_info(accounts_iter)?;
    let queued_match_ai = next_account_info(accounts_iter)?;

    if !caller.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let (queue_pda, _) = Pubkey::find_program_address(&[QUEUE_SEED, &queue_id], program_id);
    if queue_pda != *queue_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }

    let (queued_match_pda, _) =
        Pubkey::find_program_address(&[QUEUED_MATCH_SEED, &match_id], program_id);
    if queued_match_pda != *queued_match_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }

    if queue_ai.owner != program_id || queue_ai.data_len() < QueueState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }
    if queued_match_ai.owner != program_id || queued_match_ai.data_len() < QueuedMatchState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }

    let mut queue = QueueState::unpack(&queue_ai.try_borrow_data()?)?;
    let mut queued_match = QueuedMatchState::unpack(&queued_match_ai.try_borrow_data()?)?;

    if queue.initialized != 1 || queue.queue_id != queue_id {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }
    if queued_match.initialized != 1
        || queued_match.queue_id != queue_id
        || queued_match.match_id != match_id
        || queued_match.status != QUEUED_MATCH_STATUS_PENDING
    {
        return Err(RankedFindingMatchmakingError::InvalidStatus.into());
    }

    let mut caller_allowed = queue.authority == *caller.key;
    for idx in 0..queued_match.player_count as usize {
        if queued_match.players[idx] == *caller.key {
            caller_allowed = true;
            break;
        }
    }
    if !caller_allowed {
        return Err(RankedFindingMatchmakingError::InvalidAuthority.into());
    }

    if action == SETTLE_ACTION_COMMIT {
        queued_match.status = QUEUED_MATCH_STATUS_COMMITTED;
        for idx in 0..queued_match.player_count as usize {
            let ticket_ai = next_account_info(accounts_iter)?;
            if ticket_ai.owner != program_id || ticket_ai.data_len() < TicketState::LEN {
                return Err(RankedFindingMatchmakingError::NotInitialized.into());
            }
            let mut ticket = TicketState::unpack(&ticket_ai.try_borrow_data()?)?;
            let (ticket_pda, _) = Pubkey::find_program_address(
                &[TICKET_SEED, &queue_id, queued_match.players[idx].as_ref()],
                program_id,
            );
            if ticket_pda != *ticket_ai.key {
                return Err(RankedFindingMatchmakingError::InvalidPda.into());
            }
            if ticket.status != TICKET_STATUS_MATCHED {
                return Err(RankedFindingMatchmakingError::InvalidStatus.into());
            }
            ticket.status = TICKET_STATUS_LEFT;
            ticket.updated_at = t_ms;
            ticket.pack(&mut ticket_ai.try_borrow_mut_data()?)?;
        }
    } else {
        queued_match.status = QUEUED_MATCH_STATUS_CANCELED;
        for idx in 0..queued_match.player_count as usize {
            let ticket_ai = next_account_info(accounts_iter)?;
            if ticket_ai.owner != program_id || ticket_ai.data_len() < TicketState::LEN {
                return Err(RankedFindingMatchmakingError::NotInitialized.into());
            }
            let mut ticket = TicketState::unpack(&ticket_ai.try_borrow_data()?)?;
            let (ticket_pda, _) = Pubkey::find_program_address(
                &[TICKET_SEED, &queue_id, queued_match.players[idx].as_ref()],
                program_id,
            );
            if ticket_pda != *ticket_ai.key {
                return Err(RankedFindingMatchmakingError::InvalidPda.into());
            }
            if ticket.status != TICKET_STATUS_MATCHED {
                return Err(RankedFindingMatchmakingError::InvalidStatus.into());
            }
            ticket.status = TICKET_STATUS_QUEUED;
            ticket.match_id = [0u8; 16];
            ticket.room_id = [0u8; 16];
            ticket.updated_at = t_ms;
            ticket.pack(&mut ticket_ai.try_borrow_mut_data()?)?;
        }

        queue.active_players = queue
            .active_players
            .checked_add(queued_match.player_count as u32)
            .ok_or(RankedFindingMatchmakingError::ArithmeticOverflow)?;
    }

    queue.matched_players = queue
        .matched_players
        .checked_sub(queued_match.player_count as u32)
        .ok_or(RankedFindingMatchmakingError::ArithmeticOverflow)?;
    queue.updated_at = t_ms;

    queued_match.updated_at = t_ms;

    queued_match.pack(&mut queued_match_ai.try_borrow_mut_data()?)?;
    queue.pack(&mut queue_ai.try_borrow_mut_data()?)?;

    msg!(
        "ranked_finding_matchmaking:queue_settle_match queue={:?} match={:?} action={} caller={}",
        queue_id,
        match_id,
        action,
        caller.key
    );

    Ok(())
}
