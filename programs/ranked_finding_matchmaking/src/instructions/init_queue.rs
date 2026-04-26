use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint::ProgramResult,
    msg,
    program_error::ProgramError,
    pubkey::Pubkey,
};

use crate::constants::QUEUE_SEED;
use crate::error::RankedFindingMatchmakingError;
use crate::instructions::common::{assert_system_program, create_pda_account};
use crate::state::queue::QueueState;

pub fn process_init_queue(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    queue_id: [u8; 16],
    region: u8,
    mode: u8,
    max_players: u8,
    stake_lamports: u64,
    t_ms: u64,
) -> ProgramResult {
    if max_players == 0 {
        return Err(RankedFindingMatchmakingError::InvalidPlayerCount.into());
    }

    let accounts_iter = &mut accounts.iter();
    let authority = next_account_info(accounts_iter)?;
    let queue_ai = next_account_info(accounts_iter)?;
    let system_program_ai = next_account_info(accounts_iter)?;

    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    assert_system_program(system_program_ai)?;

    let (queue_pda, queue_bump) =
        Pubkey::find_program_address(&[QUEUE_SEED, &queue_id], program_id);
    if queue_pda != *queue_ai.key {
        return Err(RankedFindingMatchmakingError::InvalidPda.into());
    }

    if queue_ai.data_len() == 0 {
        create_pda_account(
            authority,
            queue_ai,
            system_program_ai,
            program_id,
            QueueState::LEN,
            &[QUEUE_SEED, &queue_id, &[queue_bump]],
        )?;
    }

    if queue_ai.owner != program_id || queue_ai.data_len() < QueueState::LEN {
        return Err(RankedFindingMatchmakingError::NotInitialized.into());
    }

    let mut queue = QueueState::unpack(&queue_ai.try_borrow_data()?)?;
    if queue.initialized == 1 && queue.authority != *authority.key {
        return Err(RankedFindingMatchmakingError::InvalidAuthority.into());
    }

    if queue.initialized == 0 {
        queue.initialized = 1;
        queue.bump = queue_bump;
        queue.queue_id = queue_id;
        queue.authority = *authority.key;
        queue.active_players = 0;
        queue.matched_players = 0;
        queue.created_at = t_ms;
    }

    queue.region = region;
    queue.mode = mode;
    queue.max_players = max_players;
    queue.stake_lamports = stake_lamports;
    queue.updated_at = t_ms;

    queue.pack(&mut queue_ai.try_borrow_mut_data()?)?;

    msg!(
        "ranked_finding_matchmaking:init_queue queue={:?} region={} mode={} max_players={} stake={}",
        queue_id,
        region,
        mode,
        max_players,
        stake_lamports
    );

    Ok(())
}
