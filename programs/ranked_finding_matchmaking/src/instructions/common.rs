use solana_program::{
    account_info::AccountInfo, entrypoint::ProgramResult, program::invoke_signed,
    program_error::ProgramError, pubkey::Pubkey, rent::Rent, system_instruction, system_program,
    sysvar::Sysvar,
};

use crate::error::RankedFindingMatchmakingError;

pub fn read_u32(data: &[u8], from: usize) -> Result<u32, ProgramError> {
    let slice: [u8; 4] = data
        .get(from..from + 4)
        .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?
        .try_into()
        .map_err(|_| RankedFindingMatchmakingError::InvalidInstruction)?;
    Ok(u32::from_le_bytes(slice))
}

pub fn read_u64(data: &[u8], from: usize) -> Result<u64, ProgramError> {
    let slice: [u8; 8] = data
        .get(from..from + 8)
        .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?
        .try_into()
        .map_err(|_| RankedFindingMatchmakingError::InvalidInstruction)?;
    Ok(u64::from_le_bytes(slice))
}

pub fn read_id_16(data: &[u8], from: usize) -> Result<[u8; 16], ProgramError> {
    data.get(from..from + 16)
        .ok_or(RankedFindingMatchmakingError::InvalidInstruction)?
        .try_into()
        .map_err(|_| RankedFindingMatchmakingError::InvalidInstruction.into())
}

pub fn create_pda_account<'a>(
    payer: &AccountInfo<'a>,
    pda_account: &AccountInfo<'a>,
    system_program_ai: &AccountInfo<'a>,
    owner: &Pubkey,
    space: usize,
    seeds: &[&[u8]],
) -> ProgramResult {
    let rent = Rent::get()?;
    let lamports = rent.minimum_balance(space);
    let ix = system_instruction::create_account(
        payer.key,
        pda_account.key,
        lamports,
        space as u64,
        owner,
    );
    invoke_signed(
        &ix,
        &[
            payer.clone(),
            pda_account.clone(),
            system_program_ai.clone(),
        ],
        &[seeds],
    )?;
    Ok(())
}

pub fn assert_system_program(system_program_ai: &AccountInfo) -> ProgramResult {
    if *system_program_ai.key != system_program::id() {
        return Err(ProgramError::IncorrectProgramId);
    }
    Ok(())
}
