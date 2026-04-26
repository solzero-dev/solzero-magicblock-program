use solana_program::program_error::ProgramError;
use solana_program::pubkey::Pubkey;

use crate::constants::MAX_MATCH_PLAYERS;

#[derive(Clone, Copy, Debug)]
pub struct QueuedMatchState {
    pub initialized: u8,
    pub bump: u8,
    pub queue_id: [u8; 16],
    pub match_id: [u8; 16],
    pub room_id: [u8; 16],
    pub status: u8,
    pub player_count: u8,
    pub accepted_mask: u16,
    pub players: [Pubkey; MAX_MATCH_PLAYERS],
    pub created_at: u64,
    pub updated_at: u64,
}

impl QueuedMatchState {
    pub const LEN: usize = 1 + 1 + 16 + 16 + 16 + 1 + 1 + 2 + (32 * MAX_MATCH_PLAYERS) + 8 + 8;

    pub fn unpack(data: &[u8]) -> Result<Self, ProgramError> {
        if data.len() < Self::LEN {
            return Err(ProgramError::InvalidAccountData);
        }

        let mut players = [Pubkey::default(); MAX_MATCH_PLAYERS];
        for (idx, item) in players.iter_mut().enumerate() {
            let from = 54 + (idx * 32);
            let to = from + 32;
            *item = Pubkey::new_from_array(
                data[from..to]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            );
        }

        Ok(Self {
            initialized: data[0],
            bump: data[1],
            queue_id: data[2..18]
                .try_into()
                .map_err(|_| ProgramError::InvalidAccountData)?,
            match_id: data[18..34]
                .try_into()
                .map_err(|_| ProgramError::InvalidAccountData)?,
            room_id: data[34..50]
                .try_into()
                .map_err(|_| ProgramError::InvalidAccountData)?,
            status: data[50],
            player_count: data[51],
            accepted_mask: u16::from_le_bytes(
                data[52..54]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            players,
            created_at: u64::from_le_bytes(
                data[310..318]
                    .try_into()
                    .map_err(|_| ProgramError::InvalidAccountData)?,
            ),
            updated_at: u64::from_le_bytes(
                data[318..326]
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
        data[18..34].copy_from_slice(&self.match_id);
        data[34..50].copy_from_slice(&self.room_id);
        data[50] = self.status;
        data[51] = self.player_count;
        data[52..54].copy_from_slice(&self.accepted_mask.to_le_bytes());

        for (idx, item) in self.players.iter().enumerate() {
            let from = 54 + (idx * 32);
            let to = from + 32;
            data[from..to].copy_from_slice(item.as_ref());
        }

        data[310..318].copy_from_slice(&self.created_at.to_le_bytes());
        data[318..326].copy_from_slice(&self.updated_at.to_le_bytes());
        Ok(())
    }
}
