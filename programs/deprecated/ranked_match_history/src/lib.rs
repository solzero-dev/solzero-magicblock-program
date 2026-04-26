use solana_program::{
    account_info::{next_account_info, AccountInfo},
    entrypoint,
    entrypoint::ProgramResult,
    msg,
    program::{invoke_signed},
    program_error::ProgramError,
    pubkey::Pubkey,
    rent::Rent,
    system_instruction,
    system_program,
    sysvar::Sysvar,
};
use thiserror::Error;

entrypoint!(process_instruction);

const CONFIG_SEED: &[u8] = b"history_config";
const MATCH_SEED: &[u8] = b"history_match";
const EVENT_SEED: &[u8] = b"history_event";

const IX_INIT_CONFIG: u8 = 0;
const IX_CREATE_MATCH: u8 = 1;
const IX_APPEND_EVENT: u8 = 2;
const IX_FINALIZE_MATCH: u8 = 3;
const IX_MARK_CLAIMED: u8 = 4;

const NOTE_LEN: usize = 64;
const CLAIM_MAX: usize = 32;

#[derive(Error, Debug, Copy, Clone)]
pub enum HistoryError {
    #[error("invalid instruction")]
    InvalidInstruction,
    #[error("invalid account")]
    InvalidAccount,
    #[error("unauthorized")]
    Unauthorized,
    #[error("already initialized")]
    AlreadyInitialized,
    #[error("not initialized")]
    NotInitialized,
    #[error("already finalized")]
    AlreadyFinalized,
    #[error("claim list full")]
    ClaimListFull,
}

impl From<HistoryError> for ProgramError {
    fn from(value: HistoryError) -> Self {
        ProgramError::Custom(value as u32)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct HistoryConfig {
    initialized: u8,
    bump: u8,
    authority: [u8; 32],
}

impl HistoryConfig {
    const LEN: usize = 34;

    fn unpack(data: &[u8]) -> Result<Self, ProgramError> {
        if data.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        let mut authority = [0u8; 32];
        authority.copy_from_slice(&data[2..34]);
        Ok(Self {
            initialized: data[0],
            bump: data[1],
            authority,
        })
    }

    fn pack(&self, dst: &mut [u8]) -> ProgramResult {
        if dst.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        dst[0] = self.initialized;
        dst[1] = self.bump;
        dst[2..34].copy_from_slice(&self.authority);
        Ok(())
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct MatchRecord {
    initialized: u8,
    bump: u8,
    match_id: [u8; 16],
    created_at: u64,
    finalized: u8,
    winner: [u8; 32],
    reason: u8,
    event_count: u32,
    claim_count: u8,
    claimers: [[u8; 32]; CLAIM_MAX],
}

impl Default for MatchRecord {
    fn default() -> Self {
        Self {
            initialized: 0,
            bump: 0,
            match_id: [0u8; 16],
            created_at: 0,
            finalized: 0,
            winner: [0u8; 32],
            reason: 0,
            event_count: 0,
            claim_count: 0,
            claimers: [[0u8; 32]; CLAIM_MAX],
        }
    }
}

impl MatchRecord {
    const LEN: usize = 1 + 1 + 16 + 8 + 1 + 32 + 1 + 4 + 1 + (32 * CLAIM_MAX);

    fn unpack(data: &[u8]) -> Result<Self, ProgramError> {
        if data.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        let mut cursor = 0usize;
        let initialized = data[cursor];
        cursor += 1;
        let bump = data[cursor];
        cursor += 1;

        let mut match_id = [0u8; 16];
        match_id.copy_from_slice(&data[cursor..cursor + 16]);
        cursor += 16;

        let created_at = u64::from_le_bytes(data[cursor..cursor + 8].try_into().map_err(|_| ProgramError::InvalidAccountData)?);
        cursor += 8;

        let finalized = data[cursor];
        cursor += 1;

        let mut winner = [0u8; 32];
        winner.copy_from_slice(&data[cursor..cursor + 32]);
        cursor += 32;

        let reason = data[cursor];
        cursor += 1;

        let event_count = u32::from_le_bytes(data[cursor..cursor + 4].try_into().map_err(|_| ProgramError::InvalidAccountData)?);
        cursor += 4;

        let claim_count = data[cursor];
        cursor += 1;

        let mut claimers = [[0u8; 32]; CLAIM_MAX];
        for item in claimers.iter_mut().take(CLAIM_MAX) {
            item.copy_from_slice(&data[cursor..cursor + 32]);
            cursor += 32;
        }

        Ok(Self {
            initialized,
            bump,
            match_id,
            created_at,
            finalized,
            winner,
            reason,
            event_count,
            claim_count,
            claimers,
        })
    }

    fn pack(&self, dst: &mut [u8]) -> ProgramResult {
        if dst.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        let mut cursor = 0usize;
        dst[cursor] = self.initialized;
        cursor += 1;
        dst[cursor] = self.bump;
        cursor += 1;
        dst[cursor..cursor + 16].copy_from_slice(&self.match_id);
        cursor += 16;
        dst[cursor..cursor + 8].copy_from_slice(&self.created_at.to_le_bytes());
        cursor += 8;
        dst[cursor] = self.finalized;
        cursor += 1;
        dst[cursor..cursor + 32].copy_from_slice(&self.winner);
        cursor += 32;
        dst[cursor] = self.reason;
        cursor += 1;
        dst[cursor..cursor + 4].copy_from_slice(&self.event_count.to_le_bytes());
        cursor += 4;
        dst[cursor] = self.claim_count;
        cursor += 1;
        for item in self.claimers.iter().take(CLAIM_MAX) {
            dst[cursor..cursor + 32].copy_from_slice(item);
            cursor += 32;
        }
        Ok(())
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct MatchEvent {
    initialized: u8,
    bump: u8,
    match_key: [u8; 32],
    index: u32,
    kind: u8,
    actor: [u8; 32],
    target: [u8; 32],
    t_ms: u64,
    amount_lamports: u64,
    note: [u8; NOTE_LEN],
}

impl Default for MatchEvent {
    fn default() -> Self {
        Self {
            initialized: 0,
            bump: 0,
            match_key: [0; 32],
            index: 0,
            kind: 0,
            actor: [0; 32],
            target: [0; 32],
            t_ms: 0,
            amount_lamports: 0,
            note: [0; NOTE_LEN],
        }
    }
}

impl MatchEvent {
    const LEN: usize = 1 + 1 + 32 + 4 + 1 + 32 + 32 + 8 + 8 + NOTE_LEN;

    fn pack(&self, dst: &mut [u8]) -> ProgramResult {
        if dst.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        let mut cursor = 0usize;
        dst[cursor] = self.initialized;
        cursor += 1;
        dst[cursor] = self.bump;
        cursor += 1;
        dst[cursor..cursor + 32].copy_from_slice(&self.match_key);
        cursor += 32;
        dst[cursor..cursor + 4].copy_from_slice(&self.index.to_le_bytes());
        cursor += 4;
        dst[cursor] = self.kind;
        cursor += 1;
        dst[cursor..cursor + 32].copy_from_slice(&self.actor);
        cursor += 32;
        dst[cursor..cursor + 32].copy_from_slice(&self.target);
        cursor += 32;
        dst[cursor..cursor + 8].copy_from_slice(&self.t_ms.to_le_bytes());
        cursor += 8;
        dst[cursor..cursor + 8].copy_from_slice(&self.amount_lamports.to_le_bytes());
        cursor += 8;
        dst[cursor..cursor + NOTE_LEN].copy_from_slice(&self.note);
        Ok(())
    }
}

fn create_pda_account<'a>(
    payer: &AccountInfo<'a>,
    pda: &AccountInfo<'a>,
    system_program_ai: &AccountInfo<'a>,
    owner: &Pubkey,
    seeds: &[&[u8]],
    space: usize,
) -> ProgramResult {
    let rent = Rent::get()?;
    let lamports = rent.minimum_balance(space);
    let ix = system_instruction::create_account(
        payer.key,
        pda.key,
        lamports,
        space as u64,
        owner,
    );
    invoke_signed(
        &ix,
        &[payer.clone(), pda.clone(), system_program_ai.clone()],
        &[seeds],
    )
}

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let (ix_tag, rest) = instruction_data
        .split_first()
        .ok_or(HistoryError::InvalidInstruction)?;

    match *ix_tag {
        IX_INIT_CONFIG => process_init_config(program_id, accounts),
        IX_CREATE_MATCH => process_create_match(program_id, accounts, rest),
        IX_APPEND_EVENT => process_append_event(program_id, accounts, rest),
        IX_FINALIZE_MATCH => process_finalize_match(program_id, accounts, rest),
        IX_MARK_CLAIMED => process_mark_claimed(program_id, accounts, rest),
        _ => Err(HistoryError::InvalidInstruction.into()),
    }
}

fn process_init_config(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let mut iter = accounts.iter();
    let payer = next_account_info(&mut iter)?;
    let authority = next_account_info(&mut iter)?;
    let config_ai = next_account_info(&mut iter)?;
    let system_program_ai = next_account_info(&mut iter)?;

    if !payer.is_signer || !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    if system_program_ai.key != &system_program::id() {
        return Err(HistoryError::InvalidAccount.into());
    }

    let (config_pda, bump) = Pubkey::find_program_address(&[CONFIG_SEED], program_id);
    if config_ai.key != &config_pda {
        return Err(HistoryError::InvalidAccount.into());
    }

    if config_ai.data_len() == 0 {
        create_pda_account(
            payer,
            config_ai,
            system_program_ai,
            program_id,
            &[CONFIG_SEED, &[bump]],
            HistoryConfig::LEN,
        )?;
    }

    let mut cfg = HistoryConfig::unpack(&config_ai.try_borrow_data()?)?;
    if cfg.initialized == 1 {
        return Err(HistoryError::AlreadyInitialized.into());
    }
    cfg.initialized = 1;
    cfg.bump = bump;
    cfg.authority = authority.key.to_bytes();
    cfg.pack(&mut config_ai.try_borrow_mut_data()?)?;
    msg!("ranked_match_history:init_config authority={}", authority.key);
    Ok(())
}

fn assert_authority(config_ai: &AccountInfo, authority: &AccountInfo) -> ProgramResult {
    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let cfg = HistoryConfig::unpack(&config_ai.try_borrow_data()?)?;
    if cfg.initialized != 1 {
        return Err(HistoryError::NotInitialized.into());
    }
    if cfg.authority != authority.key.to_bytes() {
        return Err(HistoryError::Unauthorized.into());
    }
    Ok(())
}

fn process_create_match(program_id: &Pubkey, accounts: &[AccountInfo], rest: &[u8]) -> ProgramResult {
    if rest.len() < 24 {
        return Err(HistoryError::InvalidInstruction.into());
    }
    let mut match_id = [0u8; 16];
    match_id.copy_from_slice(&rest[0..16]);
    let created_at = u64::from_le_bytes(rest[16..24].try_into().map_err(|_| ProgramError::InvalidInstructionData)?);

    let mut iter = accounts.iter();
    let payer = next_account_info(&mut iter)?;
    let authority = next_account_info(&mut iter)?;
    let config_ai = next_account_info(&mut iter)?;
    let match_ai = next_account_info(&mut iter)?;
    let system_program_ai = next_account_info(&mut iter)?;

    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    assert_authority(config_ai, authority)?;

    let (config_pda, _) = Pubkey::find_program_address(&[CONFIG_SEED], program_id);
    if config_ai.key != &config_pda {
        return Err(HistoryError::InvalidAccount.into());
    }

    let (match_pda, bump) = Pubkey::find_program_address(&[MATCH_SEED, &match_id], program_id);
    if match_ai.key != &match_pda {
        return Err(HistoryError::InvalidAccount.into());
    }

    if match_ai.data_len() == 0 {
        create_pda_account(
            payer,
            match_ai,
            system_program_ai,
            program_id,
            &[MATCH_SEED, &match_id, &[bump]],
            MatchRecord::LEN,
        )?;
    }

    let mut record = MatchRecord::unpack(&match_ai.try_borrow_data()?)?;
    if record.initialized == 1 {
        return Err(HistoryError::AlreadyInitialized.into());
    }
    record.initialized = 1;
    record.bump = bump;
    record.match_id = match_id;
    record.created_at = created_at;
    record.pack(&mut match_ai.try_borrow_mut_data()?)?;
    msg!("ranked_match_history:create_match id={:?}", match_id);
    Ok(())
}

fn process_append_event(program_id: &Pubkey, accounts: &[AccountInfo], rest: &[u8]) -> ProgramResult {
    if rest.len() < 16 + 4 + 1 + 32 + 32 + 8 + 8 + NOTE_LEN {
        return Err(HistoryError::InvalidInstruction.into());
    }
    let mut cursor = 0usize;
    let mut match_id = [0u8; 16];
    match_id.copy_from_slice(&rest[cursor..cursor + 16]);
    cursor += 16;
    let index = u32::from_le_bytes(rest[cursor..cursor + 4].try_into().map_err(|_| ProgramError::InvalidInstructionData)?);
    cursor += 4;
    let kind = rest[cursor];
    cursor += 1;
    let mut actor = [0u8; 32];
    actor.copy_from_slice(&rest[cursor..cursor + 32]);
    cursor += 32;
    let mut target = [0u8; 32];
    target.copy_from_slice(&rest[cursor..cursor + 32]);
    cursor += 32;
    let t_ms = u64::from_le_bytes(rest[cursor..cursor + 8].try_into().map_err(|_| ProgramError::InvalidInstructionData)?);
    cursor += 8;
    let amount_lamports = u64::from_le_bytes(rest[cursor..cursor + 8].try_into().map_err(|_| ProgramError::InvalidInstructionData)?);
    cursor += 8;
    let mut note = [0u8; NOTE_LEN];
    note.copy_from_slice(&rest[cursor..cursor + NOTE_LEN]);

    let mut iter = accounts.iter();
    let payer = next_account_info(&mut iter)?;
    let authority = next_account_info(&mut iter)?;
    let config_ai = next_account_info(&mut iter)?;
    let match_ai = next_account_info(&mut iter)?;
    let event_ai = next_account_info(&mut iter)?;
    let system_program_ai = next_account_info(&mut iter)?;

    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    assert_authority(config_ai, authority)?;

    let (match_pda, _) = Pubkey::find_program_address(&[MATCH_SEED, &match_id], program_id);
    if match_ai.key != &match_pda {
        return Err(HistoryError::InvalidAccount.into());
    }
    let mut record = MatchRecord::unpack(&match_ai.try_borrow_data()?)?;
    if record.initialized != 1 {
        return Err(HistoryError::NotInitialized.into());
    }

    let index_bytes = index.to_le_bytes();
    let (event_pda, bump) = Pubkey::find_program_address(&[EVENT_SEED, &match_id, &index_bytes], program_id);
    if event_ai.key != &event_pda {
        return Err(HistoryError::InvalidAccount.into());
    }

    if event_ai.data_len() == 0 {
        create_pda_account(
            payer,
            event_ai,
            system_program_ai,
            program_id,
            &[EVENT_SEED, &match_id, &index_bytes, &[bump]],
            MatchEvent::LEN,
        )?;
    }

    let event = MatchEvent {
        initialized: 1,
        bump,
        match_key: match_pda.to_bytes(),
        index,
        kind,
        actor,
        target,
        t_ms,
        amount_lamports,
        note,
    };
    event.pack(&mut event_ai.try_borrow_mut_data()?)?;

    record.event_count = record.event_count.max(index.saturating_add(1));
    record.pack(&mut match_ai.try_borrow_mut_data()?)?;
    msg!("ranked_match_history:append_event idx={} kind={}", index, kind);
    Ok(())
}

fn process_finalize_match(program_id: &Pubkey, accounts: &[AccountInfo], rest: &[u8]) -> ProgramResult {
    if rest.len() < 16 + 32 + 1 {
        return Err(HistoryError::InvalidInstruction.into());
    }
    let mut match_id = [0u8; 16];
    match_id.copy_from_slice(&rest[0..16]);
    let mut winner = [0u8; 32];
    winner.copy_from_slice(&rest[16..48]);
    let reason = rest[48];

    let mut iter = accounts.iter();
    let authority = next_account_info(&mut iter)?;
    let config_ai = next_account_info(&mut iter)?;
    let match_ai = next_account_info(&mut iter)?;

    assert_authority(config_ai, authority)?;

    let (match_pda, _) = Pubkey::find_program_address(&[MATCH_SEED, &match_id], program_id);
    if match_ai.key != &match_pda {
        return Err(HistoryError::InvalidAccount.into());
    }

    let mut record = MatchRecord::unpack(&match_ai.try_borrow_data()?)?;
    if record.initialized != 1 {
        return Err(HistoryError::NotInitialized.into());
    }
    if record.finalized == 1 {
        return Err(HistoryError::AlreadyFinalized.into());
    }
    record.finalized = 1;
    record.winner = winner;
    record.reason = reason;
    record.pack(&mut match_ai.try_borrow_mut_data()?)?;
    msg!("ranked_match_history:finalize reason={}", reason);
    Ok(())
}

fn process_mark_claimed(program_id: &Pubkey, accounts: &[AccountInfo], rest: &[u8]) -> ProgramResult {
    if rest.len() < 16 + 32 {
        return Err(HistoryError::InvalidInstruction.into());
    }
    let mut match_id = [0u8; 16];
    match_id.copy_from_slice(&rest[0..16]);
    let mut player = [0u8; 32];
    player.copy_from_slice(&rest[16..48]);

    let mut iter = accounts.iter();
    let authority = next_account_info(&mut iter)?;
    let config_ai = next_account_info(&mut iter)?;
    let match_ai = next_account_info(&mut iter)?;

    assert_authority(config_ai, authority)?;

    let (match_pda, _) = Pubkey::find_program_address(&[MATCH_SEED, &match_id], program_id);
    if match_ai.key != &match_pda {
        return Err(HistoryError::InvalidAccount.into());
    }

    let mut record = MatchRecord::unpack(&match_ai.try_borrow_data()?)?;
    if record.initialized != 1 {
        return Err(HistoryError::NotInitialized.into());
    }

    for i in 0..record.claim_count as usize {
        if record.claimers[i] == player {
            return Ok(());
        }
    }
    if (record.claim_count as usize) >= CLAIM_MAX {
        return Err(HistoryError::ClaimListFull.into());
    }
    record.claimers[record.claim_count as usize] = player;
    record.claim_count = record.claim_count.saturating_add(1);
    record.pack(&mut match_ai.try_borrow_mut_data()?)?;
    msg!("ranked_match_history:mark_claimed");
    Ok(())
}
