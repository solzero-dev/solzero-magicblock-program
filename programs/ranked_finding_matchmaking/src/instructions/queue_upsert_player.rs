use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::constants::{QUEUE_SEED, TICKET_SEED};
use crate::error::RankedFindingMatchmakingError;
use crate::instructions::common::{assert_system_program, create_pda_account};
use crate::state::queue::QueueState;
use crate::state::ticket::TicketState;
use crate::types::{TICKET_STATUS_MATCHED, TICKET_STATUS_QUEUED};

pub fn process_queue_upsert_player(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    queue_id: [u8; 16],
    rating: u32,
    t_ms: u64,
) -> ProgramResult {
    let accounts_iter = &mut accounts.iter();
    let player = next_account_info(accounts_iter)?;
    let queue_ai = next_account_info(accounts_iter)?;
    let ticket_ai = next_account_info(accounts_iter)?;
    let system_program_ai = next_account_info(accounts_iter)?;

    if !player.is_signer {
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

    let (ticket_pda, ticket_bump) =
        Pubkey::find_program_address(&[TICKET_SEED, &queue_id, player.key.as_ref()], program_id);
    if ticket_pda != *ticket_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }

    if ticket_ai.data_len() == 0 {
        create_pda_account(
            player,
            ticket_ai,
            system_program_ai,
            program_id,
            TicketState::LEN,
            &[TICKET_SEED, &queue_id, player.key.as_ref(), &[ticket_bump]],
        )?;
    }

    if ticket_ai.owner != program_id || ticket_ai.data_len() < TicketState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }

    let mut ticket = TicketState::unpack(&ticket_ai.try_borrow_data()?)?;
    if ticket.initialized == 1 {
        if ticket.player != *player.key || ticket.queue_id != queue_id {
            return Err(RankedFindingMatchmakingError::InvalidOwner.into());
        }

        if ticket.status == TICKET_STATUS_MATCHED {
            return Err(RankedFindingMatchmakingError::InvalidStatus.into());
        }

        if ticket.status != TICKET_STATUS_QUEUED {
            queue.active_players = queue
                .active_players
                .checked_add(1)
                .ok_or(RankedFindingMatchmakingError::ArithmeticOverflow)?;
        }
    } else {
        ticket.initialized = 1;
        ticket.bump = ticket_bump;
        ticket.queue_id = queue_id;
        ticket.player = *player.key;
        queue.active_players = queue
            .active_players
            .checked_add(1)
            .ok_or(RankedFindingMatchmakingError::ArithmeticOverflow)?;
        ticket.joined_at = t_ms;
    }

    ticket.rating = rating;
    ticket.updated_at = t_ms;
    ticket.status = TICKET_STATUS_QUEUED;
    ticket.match_id = [0u8; 16];
    ticket.room_id = [0u8; 16];

    queue.updated_at = t_ms;

    ticket.pack(&mut ticket_ai.try_borrow_mut_data()?)?;
    queue.pack(&mut queue_ai.try_borrow_mut_data()?)?;

    msg!(
        "ranked_finding_matchmaking:queue_upsert_player queue={:?} player={} rating={} active={}",
        queue_id,
        player.key,
        rating,
        queue.active_players
    );

    Ok(())
}
