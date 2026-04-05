use anchor_lang::prelude::*;
use ephemeral_rollups_sdk::anchor::{commit, delegate, ephemeral};
use ephemeral_rollups_sdk::cpi::DelegateConfig;
use ephemeral_rollups_sdk::ephem::{commit_accounts, commit_and_undelegate_accounts};

declare_id!("99EDguBKX9mVcF22tJgkCd6w5M9RjoQPKgetug6teinz");

pub const MATCH_SEED: &[u8] = b"match";
pub const PLAYER_SEED: &[u8] = b"player";
pub const STREAM_SEED: &[u8] = b"stream";

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

#[account]
pub struct MatchState {
    pub host: Pubkey,
    pub room_id: String,
    pub seed: u64,
    pub created_at: i64,
    pub wave_number: u32,
    pub enemies_remaining: u32,
    pub player_count: u16,
}

impl MatchState {
  pub const MAX_ROOM_ID_LEN: usize = 32;
  pub const SIZE: usize =
      32 + (4 + Self::MAX_ROOM_ID_LEN) + 8 + 8 + 4 + 4 + 2;
}

#[account]
pub struct MatchStream {
    pub host: Pubkey,
    pub room_id: String,
    pub seq: u64,
    pub kind: u8, // 0 = player update, 1 = skill
    pub player: Pubkey,
    pub position: Vec3,
    pub rotation: Quat,
    pub animation: u8,
    pub skill_kind: u8,
    pub skill_dir: Vec3,
    pub timestamp: i64,
}

impl MatchStream {
    pub const MAX_ROOM_ID_LEN: usize = 32;
    pub const SIZE: usize = 32
        + (4 + Self::MAX_ROOM_ID_LEN)
        + 8
        + 1
        + 32
        + 12
        + 16
        + 1
        + 1
        + 12
        + 8;
}

#[account]
pub struct PlayerState {
    pub match_pda: Pubkey,
    pub player: Pubkey,
    pub position: Vec3,
    pub rotation: Quat,
    pub animation: u8,
    pub last_skill: u8,
    pub last_skill_ts: i64,
    pub last_skill_dir: Vec3,
}

impl PlayerState {
    pub const SIZE: usize = 32 + 32 + 12 + 16 + 1 + 1 + 8 + 12;
}

#[event]
pub struct SkillCast {
    pub room_id: String,
    pub player: Pubkey,
    pub kind: u8,
    pub dir: Vec3,
    pub timestamp: i64,
}

#[ephemeral]
#[program]
pub mod caps_wars_game_server {
    use super::*;

    pub fn initialize_match(ctx: Context<InitializeMatch>, room_id: String, seed: u64) -> Result<()> {
        require!(
            room_id.as_bytes().len() <= MatchState::MAX_ROOM_ID_LEN,
            CapsWarsError::RoomIdTooLong
        );

        let match_state = &mut ctx.accounts.match_state;
        match_state.host = ctx.accounts.payer.key();
        match_state.room_id = room_id;
        match_state.seed = seed;
        match_state.created_at = Clock::get()?.unix_timestamp;
        match_state.wave_number = 0;
        match_state.enemies_remaining = 0;
        match_state.player_count = 0;

        let stream = &mut ctx.accounts.match_stream;
        stream.host = match_state.host;
        stream.room_id = match_state.room_id.clone();
        stream.seq = 0;
        stream.kind = 0;
        stream.player = Pubkey::default();
        stream.position = Vec3::default();
        stream.rotation = Quat::default();
        stream.animation = 0;
        stream.skill_kind = 0;
        stream.skill_dir = Vec3::default();
        stream.timestamp = Clock::get()?.unix_timestamp;
        Ok(())
    }

    pub fn join_match(ctx: Context<JoinMatch>) -> Result<()> {
        let match_state = &mut ctx.accounts.match_state;
        let player_state = &mut ctx.accounts.player_state;

        match_state.player_count = match_state.player_count.saturating_add(1);

        player_state.match_pda = match_state.key();
        player_state.player = ctx.accounts.payer.key();
        player_state.position = Vec3::default();
        player_state.rotation = Quat::default();
        player_state.animation = 0;
        player_state.last_skill = 0;
        player_state.last_skill_ts = 0;
        player_state.last_skill_dir = Vec3::default();

        Ok(())
    }

    pub fn update_player(ctx: Context<UpdatePlayer>, position: Vec3, rotation: Quat, animation: u8) -> Result<()> {
        let player_state = &mut ctx.accounts.player_state;
        player_state.position = position;
        player_state.rotation = rotation;
        player_state.animation = animation;
        Ok(())
    }

    pub fn cast_skill(ctx: Context<CastSkill>, kind: u8, dir: Vec3) -> Result<()> {
        let match_state = &ctx.accounts.match_state;
        let player_state = &mut ctx.accounts.player_state;
        let ts = Clock::get()?.unix_timestamp;

        player_state.last_skill = kind;
        player_state.last_skill_ts = ts;
        player_state.last_skill_dir = dir;

        emit!(SkillCast {
            room_id: match_state.room_id.clone(),
            player: player_state.player,
            kind,
            dir,
            timestamp: ts,
        });

        Ok(())
    }

    // ------------------------------------------------------------------------
    // Match stream (fast MVP sync channel)
    // ------------------------------------------------------------------------

    pub fn stream_update_player(
        ctx: Context<StreamUpdatePlayer>,
        room_id: String,
        player: Pubkey,
        position: Vec3,
        rotation: Quat,
        animation: u8,
    ) -> Result<()> {
        require!(
            room_id.as_bytes().len() <= MatchStream::MAX_ROOM_ID_LEN,
            CapsWarsError::RoomIdTooLong
        );

        let stream = &mut ctx.accounts.match_stream;
        stream.seq = stream.seq.saturating_add(1);
        stream.kind = 0;
        stream.player = player;
        stream.position = position;
        stream.rotation = rotation;
        stream.animation = animation;
        stream.timestamp = Clock::get()?.unix_timestamp;
        Ok(())
    }

    pub fn stream_cast_skill(
        ctx: Context<StreamCastSkill>,
        room_id: String,
        player: Pubkey,
        kind: u8,
        dir: Vec3,
    ) -> Result<()> {
        require!(
            room_id.as_bytes().len() <= MatchStream::MAX_ROOM_ID_LEN,
            CapsWarsError::RoomIdTooLong
        );

        let stream = &mut ctx.accounts.match_stream;
        stream.seq = stream.seq.saturating_add(1);
        stream.kind = 1;
        stream.player = player;
        stream.skill_kind = kind;
        stream.skill_dir = dir;
        stream.timestamp = Clock::get()?.unix_timestamp;
        Ok(())
    }

    pub fn delegate_match(ctx: Context<DelegateInput>, room_id: String) -> Result<()> {
        let seed = room_id.as_bytes();
        ctx.accounts.delegate_pda(
            &ctx.accounts.payer,
            &[MATCH_SEED, seed],
            DelegateConfig::default(),
        )?;
        Ok(())
    }

    pub fn delegate_player(ctx: Context<DelegateInput>, match_pda: Pubkey, player: Pubkey) -> Result<()> {
        ctx.accounts.delegate_pda(
            &ctx.accounts.payer,
            &[PLAYER_SEED, match_pda.as_ref(), player.as_ref()],
            DelegateConfig::default(),
        )?;
        Ok(())
    }

    pub fn delegate_stream(ctx: Context<DelegateInput>, room_id: String) -> Result<()> {
        let seed = room_id.as_bytes();
        ctx.accounts.delegate_pda(
            &ctx.accounts.payer,
            &[STREAM_SEED, seed],
            DelegateConfig::default(),
        )?;
        Ok(())
    }

    pub fn commit_match(ctx: Context<CommitOrUndelegateMatch>, _room_id: String) -> Result<()> {
        commit_accounts(
            &ctx.accounts.payer,
            vec![&ctx.accounts.match_state.to_account_info()],
            &ctx.accounts.magic_context,
            &ctx.accounts.magic_program,
        )?;
        Ok(())
    }

    pub fn undelegate_match(ctx: Context<CommitOrUndelegateMatch>, _room_id: String) -> Result<()> {
        commit_and_undelegate_accounts(
            &ctx.accounts.payer,
            vec![&ctx.accounts.match_state.to_account_info()],
            &ctx.accounts.magic_context,
            &ctx.accounts.magic_program,
        )?;
        Ok(())
    }

    pub fn commit_player(ctx: Context<CommitOrUndelegatePlayer>) -> Result<()> {
        commit_accounts(
            &ctx.accounts.payer,
            vec![&ctx.accounts.player_state.to_account_info()],
            &ctx.accounts.magic_context,
            &ctx.accounts.magic_program,
        )?;
        Ok(())
    }

    pub fn undelegate_player(ctx: Context<CommitOrUndelegatePlayer>) -> Result<()> {
        commit_and_undelegate_accounts(
            &ctx.accounts.payer,
            vec![&ctx.accounts.player_state.to_account_info()],
            &ctx.accounts.magic_context,
            &ctx.accounts.magic_program,
        )?;
        Ok(())
    }
}

#[derive(Accounts)]
#[instruction(room_id: String)]
pub struct InitializeMatch<'info> {
    #[account(
        init,
        payer = payer,
        space = 8 + MatchState::SIZE,
        seeds = [MATCH_SEED, room_id.as_bytes()],
        bump
    )]
    pub match_state: Account<'info, MatchState>,

    #[account(
        init,
        payer = payer,
        space = 8 + MatchStream::SIZE,
        seeds = [STREAM_SEED, room_id.as_bytes()],
        bump
    )]
    pub match_stream: Account<'info, MatchStream>,

    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct JoinMatch<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(mut, has_one = host)]
    pub match_state: Account<'info, MatchState>,

    #[account(
        init,
        payer = payer,
        space = 8 + PlayerState::SIZE,
        seeds = [PLAYER_SEED, match_state.key().as_ref(), payer.key().as_ref()],
        bump
    )]
    pub player_state: Account<'info, PlayerState>,

    /// CHECK: Host is stored in match_state and validated by `has_one`.
    pub host: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdatePlayer<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    pub match_state: Account<'info, MatchState>,

    #[account(
        mut,
        seeds = [PLAYER_SEED, match_state.key().as_ref(), payer.key().as_ref()],
        bump
    )]
    pub player_state: Account<'info, PlayerState>,
}

#[derive(Accounts)]
pub struct CastSkill<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    pub match_state: Account<'info, MatchState>,

    #[account(
        mut,
        seeds = [PLAYER_SEED, match_state.key().as_ref(), payer.key().as_ref()],
        bump
    )]
    pub player_state: Account<'info, PlayerState>,
}

#[derive(Accounts)]
#[instruction(room_id: String)]
pub struct StreamUpdatePlayer<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(mut, seeds = [STREAM_SEED, room_id.as_bytes()], bump)]
    pub match_stream: Account<'info, MatchStream>,
}

#[derive(Accounts)]
#[instruction(room_id: String)]
pub struct StreamCastSkill<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(mut, seeds = [STREAM_SEED, room_id.as_bytes()], bump)]
    pub match_stream: Account<'info, MatchStream>,
}

#[delegate]
#[derive(Accounts)]
pub struct DelegateInput<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: Any PDA state account to delegate.
    #[account(mut, del)]
    pub pda: AccountInfo<'info>,
}

#[commit]
#[derive(Accounts)]
#[instruction(room_id: String)]
pub struct CommitOrUndelegateMatch<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    #[account(mut, seeds = [MATCH_SEED, room_id.as_bytes()], bump)]
    pub match_state: Account<'info, MatchState>,

    /// CHECK: Magic context account
    pub magic_context: AccountInfo<'info>,

    /// CHECK: Magic program account
    pub magic_program: AccountInfo<'info>,
}

#[commit]
#[derive(Accounts)]
pub struct CommitOrUndelegatePlayer<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    pub match_state: Account<'info, MatchState>,

    #[account(
        mut,
        seeds = [PLAYER_SEED, match_state.key().as_ref(), payer.key().as_ref()],
        bump
    )]
    pub player_state: Account<'info, PlayerState>,

    /// CHECK: Magic context account
    pub magic_context: AccountInfo<'info>,

    /// CHECK: Magic program account
    pub magic_program: AccountInfo<'info>,
}

#[error_code]
pub enum CapsWarsError {
    #[msg("room_id exceeds max length")]
    RoomIdTooLong,
}
