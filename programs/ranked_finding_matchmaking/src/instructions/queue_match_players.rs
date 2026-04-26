use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::constants::{MAX_MATCH_PLAYERS, QUEUED_MATCH_SEED, QUEUE_SEED, TICKET_SEED};
use crate::error::RankedFindingMatchmakingError;
use crate::instructions::common::{assert_system_program, create_pda_account};
use crate::state::queue::QueueState;
use crate::state::queued_match::QueuedMatchState;
use crate::state::ticket::TicketState;
use crate::types::{QUEUED_MATCH_STATUS_PENDING, TICKET_STATUS_MATCHED, TICKET_STATUS_QUEUED};

pub fn process_queue_match_players(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    queue_id: [u8; 16],
    match_id: [u8; 16],
    room_id: [u8; 16],
    player_count: u8,
    t_ms: u64,
) -> ProgramResult {
    if player_count < 2 || player_count as usize > MAX_MATCH_PLAYERS {
        return Err(RankedFindingMatchmakingError::InvalidPlayerCount.into());
    }

    let accounts_iter = &mut accounts.iter();
    let matcher = next_account_info(accounts_iter)?;
    let queue_ai = next_account_info(accounts_iter)?;
    let queued_match_ai = next_account_info(accounts_iter)?;
    let system_program_ai = next_account_info(accounts_iter)?;

    if !matcher.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    assert_system_program(system_program_ai)?;

    let (queue_pda, _) = Pubkey::find_program_address(&[QUEUE_SEED, &queue_id], program_id);
    if queue_pda != *queue_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }

    if queue_ai.owner != program_id || queue_ai.data_len() < QueueState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }
    let mut queue = QueueState::unpack(&queue_ai.try_borrow_data()?)?;
    if queue.initialized != 1 || queue.queue_id != queue_id {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }

    let (queued_match_pda, queued_match_bump) =
        Pubkey::find_program_address(&[QUEUED_MATCH_SEED, &match_id], program_id);
    if queued_match_pda != *queued_match_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }

    if queued_match_ai.data_len() == 0 {
        create_pda_account(
            matcher,
            queued_match_ai,
            system_program_ai,
            program_id,
            QueuedMatchState::LEN,
            &[QUEUED_MATCH_SEED, &match_id, &[queued_match_bump]],
        )?;
    }

    if queued_match_ai.owner != program_id || queued_match_ai.data_len() < QueuedMatchState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }

    let mut queued_match = QueuedMatchState::unpack(&queued_match_ai.try_borrow_data()?)?;
    if queued_match.initialized == 1 {
        return Err(RankedFindingMatchmakingError::AlreadyInitialized.into());
    }

    let mut players = [Pubkey::default(); MAX_MATCH_PLAYERS];
    for idx in 0..player_count as usize {
        let ticket_ai = next_account_info(accounts_iter)?;
        if ticket_ai.owner != program_id || ticket_ai.data_len() < TicketState::LEN {
            return Err(RankedFindingMatchmakingError::NotInitialized.into());
        }

        let mut ticket = TicketState::unpack(&ticket_ai.try_borrow_data()?)?;
        let (ticket_pda, _) = Pubkey::find_program_address(
            &[TICKET_SEED, &queue_id, ticket.player.as_ref()],
            program_id,
        );
        if ticket_pda != *ticket_ai.key {
            return Err(RankedFindingMatchmakingError::InvalidPda.into());
        }

        if ticket.initialized != 1
            || ticket.queue_id != queue_id
            || ticket.status != TICKET_STATUS_QUEUED
        {
            return Err(RankedFindingMatchmakingError::InvalidStatus.into());
        }

        for existing in players.iter().take(idx) {
            if *existing == ticket.player {
                return Err(RankedFindingMatchmakingError::DuplicatePlayer.into());
            }
        }

        ticket.status = TICKET_STATUS_MATCHED;
        ticket.match_id = match_id;
        ticket.room_id = room_id;
        ticket.updated_at = t_ms;
        ticket.pack(&mut ticket_ai.try_borrow_mut_data()?)?;

        players[idx] = ticket.player;
    }

    queue.active_players = queue
        .active_players
        .checked_sub(player_count as u32)
        .ok_or(RankedFindingMatchmakingError::ArithmeticOverflow)?;
    queue.matched_players = queue
        .matched_players
        .checked_add(player_count as u32)
        .ok_or(RankedFindingMatchmakingError::ArithmeticOverflow)?;
    queue.updated_at = t_ms;

    queued_match.initialized = 1;
    queued_match.bump = queued_match_bump;
    queued_match.queue_id = queue_id;
    queued_match.match_id = match_id;
    queued_match.room_id = room_id;
    queued_match.status = QUEUED_MATCH_STATUS_PENDING;
    queued_match.player_count = player_count;
    queued_match.accepted_mask = 0;
    queued_match.players = players;
    queued_match.created_at = t_ms;
    queued_match.updated_at = t_ms;

    queued_match.pack(&mut queued_match_ai.try_borrow_mut_data()?)?;
    queue.pack(&mut queue_ai.try_borrow_mut_data()?)?;

    msg!(
        "ranked_finding_matchmaking:queue_match_players queue={:?} match={:?} room={:?} players={}",
        queue_id,
        match_id,
        room_id,
        player_count
    );

    Ok(())
}
