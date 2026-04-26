#![allow(clippy::too_many_arguments)]

use solana_program::{
    account_info::AccountInfo, entrypoint, entrypoint::ProgramResult, pubkey::Pubkey,
};

use crate::constants::{
    IX_INIT_QUEUE, IX_QUEUE_LEAVE_PLAYER, IX_QUEUE_MATCH_PLAYERS, IX_QUEUE_SETTLE_MATCH,
    IX_QUEUE_UPSERT_PLAYER,
};
use crate::error::RankedFindingMatchmakingError;
use crate::instructions::common::{read_id_16, read_u32, read_u64};
use crate::instructions::{
    process_init_queue, process_queue_leave_player, process_queue_match_players,
    process_queue_settle_match, process_queue_upsert_player,
};

mod constants;
mod error;
mod instructions;
mod state;
mod types;

entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let (ix_tag, rest) = instruction_data
        .split_first()
        .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?;

    match *ix_tag {
        IX_INIT_QUEUE => {
            let queue_id = read_id_16(rest, 0)?;
            let region = *rest
                .get(16)
                .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?;
            let mode = *rest
                .get(17)
                .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?;
            let max_players = *rest
                .get(18)
                .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?;
            let stake_lamports = read_u64(rest, 19)?;
            let t_ms = read_u64(rest, 27)?;
            process_init_queue(
                program_id,
                accounts,
                queue_id,
                region,
                mode,
                max_players,
                stake_lamports,
                t_ms,
            )
        }
        IX_QUEUE_UPSERT_PLAYER => {
            let queue_id = read_id_16(rest, 0)?;
            let rating = read_u32(rest, 16)?;
            let t_ms = read_u64(rest, 20)?;
            process_queue_upsert_player(program_id, accounts, queue_id, rating, t_ms)
        }
        IX_QUEUE_LEAVE_PLAYER => {
            let queue_id = read_id_16(rest, 0)?;
            let t_ms = read_u64(rest, 16)?;
            process_queue_leave_player(program_id, accounts, queue_id, t_ms)
        }
        IX_QUEUE_MATCH_PLAYERS => {
            let queue_id = read_id_16(rest, 0)?;
            let match_id = read_id_16(rest, 16)?;
            let room_id = read_id_16(rest, 32)?;
            let player_count = *rest
                .get(48)
                .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?;
            let t_ms = read_u64(rest, 49)?;
            process_queue_match_players(
                program_id,
                accounts,
                queue_id,
                match_id,
                room_id,
                player_count,
                t_ms,
            )
        }
        IX_QUEUE_SETTLE_MATCH => {
            let queue_id = read_id_16(rest, 0)?;
            let match_id = read_id_16(rest, 16)?;
            let action = *rest
                .get(32)
                .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?;
            let t_ms = read_u64(rest, 33)?;
            process_queue_settle_match(program_id, accounts, queue_id, match_id, action, t_ms)
        }
        _ => Err(RankedFindingMatchmakingError::InvalidInstruction.into()),
    }
}
