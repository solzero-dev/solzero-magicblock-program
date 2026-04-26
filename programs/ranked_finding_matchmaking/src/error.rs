use solana_program::program_error::ProgramError;
use thiserror::Error;

#[repr(u32)]
#[derive(Error, Debug, Copy, Clone)]
pub enum RankedFindingMatchmakingError {
    #[error("invalid instruction")]
    InvalidInstruction = 1,
    #[error("invalid pda")]
    InvalidPda = 2,
    #[error("not initialized")]
    NotInitialized = 3,
    #[error("already initialized")]
    AlreadyInitialized = 4,
    #[error("invalid authority")]
    InvalidAuthority = 5,
    #[error("invalid owner")]
    InvalidOwner = 6,
    #[error("invalid player count")]
    InvalidPlayerCount = 7,
    #[error("invalid status")]
    InvalidStatus = 8,
    #[error("duplicate player")]
    DuplicatePlayer = 9,
    #[error("arithmetic overflow")]
    ArithmeticOverflow = 10,
    #[error("unsupported")]
    Unsupported = 11,
}

impl From<RankedFindingMatchmakingError> for ProgramError {
    fn from(value: RankedFindingMatchmakingError) -> Self {
        ProgramError::Custom(value as u32)
    }
}
