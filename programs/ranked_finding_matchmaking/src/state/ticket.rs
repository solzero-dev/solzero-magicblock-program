use solana_program::program_error::ProgramError;
use solana_program::pubkey::Pubkey;

#[derive(Clone, Copy, Debug)]
pub struct TicketState {
    pub initialized: u8,
    pub bump: u8,
    pub queue_id: [u8; 16],
    pub player: Pubkey,
    pub rating: u32,
    pub joined_at: u64,
    pub updated_at: u64,
    pub status: u8,
    pub match_id: [u8; 16],
    pub room_id: [u8; 16],
}

impl TicketState {
    pub const LEN: usize = 1 + 1 + 16 + 32 + 4 + 8 + 8 + 1 + 16 + 16;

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
            player: Pubkey::new_from_array(
                data[18..50]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            rating: u32::from_le_bytes(
                data[50..54]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            joined_at: u64::from_le_bytes(
                data[54..62]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            updated_at: u64::from_le_bytes(
                data[62..70]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            status: data[70],
            match_id: data[71..87]
                .try_into()
                .map_err(|_| ProgramError::InvalidAccountData)?,
            room_id: data[87..103]
                .try_into()
                .map_err(|_| ProgramError::InvalidAccountData)?,
        })
    }

    pub fn pack(&self, data: &mut [u8]) -> Result<(), ProgramError> {
        if data.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }
        data[0] = self.initialized;
        data[1] = self.bump;
        data[2..18].copy_from_slice(&self.queue_id);
        data[18..50].copy_from_slice(self.player.as_ref());
        data[50..54].copy_from_slice(&self.rating.to_le_bytes());
        data[54..62].copy_from_slice(&self.joined_at.to_le_bytes());
        data[62..70].copy_from_slice(&self.updated_at.to_le_bytes());
        data[70] = self.status;
        data[71..87].copy_from_slice(&self.match_id);
        data[87..103].copy_from_slice(&self.room_id);
        Ok(())
    }
}
