use solana_program::program_error::ProgramError;
use solana_program::pubkey::Pubkey;

#[derive(Clone, Copy, Debug)]
pub struct QueueState {
    pub initialized: u8,
    pub bump: u8,
    pub queue_id: [u8; 16],
    pub authority: Pubkey,
    pub region: u8,
    pub mode: u8,
    pub max_players: u8,
    pub stake_lamports: u64,
    pub active_players: u32,
    pub matched_players: u32,
    pub created_at: u64,
    pub updated_at: u64,
}

impl QueueState {
    pub const LEN: usize = 1 + 1 + 16 + 32 + 1 + 1 + 1 + 8 + 4 + 4 + 8 + 8;

    pub fn unpack(data: &[u8]) -> Result<Self, ProgramError> {
        if data.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        Ok(Self {
            initialized: data[0],
            bump: data[1],
            queue_id: data[2..18]
                .try_into()
                .map_err(|_| ProgramError::InvalidAccountData)?,
            authority: Pubkey::new_from_array(
                data[18..50]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            region: data[50],
            mode: data[51],
            max_players: data[52],
            stake_lamports: u64::from_le_bytes(
                data[53..61]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            active_players: u32::from_le_bytes(
                data[61..65]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            matched_players: u32::from_le_bytes(
                data[65..69]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            created_at: u64::from_le_bytes(
                data[69..77]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            updated_at: u64::from_le_bytes(
                data[77..85]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
        })
    }

    pub fn pack(&self, data: &mut [u8]) -> Result<(), ProgramError> {
        if data.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        data[0] = self.initialized;
        data[1] = self.bump;
        data[2..18].copy_from_slice(&self.queue_id);
        data[18..50].copy_from_slice(self.authority.as_ref());
        data[50] = self.region;
        data[51] = self.mode;
        data[52] = self.max_players;
        data[53..61].copy_from_slice(&self.stake_lamports.to_le_bytes());
        data[61..65].copy_from_slice(&self.active_players.to_le_bytes());
        data[65..69].copy_from_slice(&self.matched_players.to_le_bytes());
        data[69..77].copy_from_slice(&self.created_at.to_le_bytes());
        data[77..85].copy_from_slice(&self.updated_at.to_le_bytes());
        Ok(())
    }
}
