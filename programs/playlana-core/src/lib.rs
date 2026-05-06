use anchor_lang::prelude::*;

declare_id!("EQ2tfEf3XJbiCX7bsubCJUJLPBmkhWFiRXq7pjJQ59WV");

#[program]
pub mod playlana_core {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        let config = &mut ctx.accounts.config;
        config.authority = ctx.accounts.authority.key();
        config.total_matches = 0;
        config.total_players = 0;
        config.bump = ctx.bumps.config;

        msg!("[PlayLana] Program initialized by {}", ctx.accounts.authority.key());
        Ok(())
    }

    pub fn register_characters(
        ctx: Context<RegisterCharacters>,
        character_names: Vec<String>,
    ) -> Result<()> {
        require!(
            character_names.len() <= MAX_CHARACTERS,
            PlayLanaError::TooManyCharacters
        );

        let registry = &mut ctx.accounts.character_registry;
        registry.authority = ctx.accounts.authority.key();
        registry.character_count = character_names.len() as u8;
        registry.bump = ctx.bumps.character_registry;

        for (i, name) in character_names.iter().enumerate() {
            require!(
                name.len() <= MAX_CHARACTER_NAME_LEN,
                PlayLanaError::CharacterNameTooLong
            );

            registry.characters[i] = Character {
                index: i as u8,
                name: padded_string(name, MAX_CHARACTER_NAME_LEN),
                active: true,
            };
        }

        msg!("[PlayLana] Registered {} characters", character_names.len());
        Ok(())
    }

    pub fn create_player_profile(ctx: Context<CreatePlayerProfile>) -> Result<()> {
        let profile = &mut ctx.accounts.player_profile;
        let clock = Clock::get()?;

        profile.wallet = ctx.accounts.player.key();
        profile.total_crowns_earned = 0;
        profile.total_matches_played = 0;
        profile.total_matches_won = 0;
        profile.preferred_character = 0;
        profile.created_at = clock.unix_timestamp;
        profile.bump = ctx.bumps.player_profile;

        let config = &mut ctx.accounts.config;
        config.total_players = config.total_players.checked_add(1).unwrap_or(u64::MAX);

        msg!(
            "[PlayLana] Created profile for player {}",
            ctx.accounts.player.key()
        );
        Ok(())
    }

    pub fn update_preferred_character(
        ctx: Context<UpdatePreferredCharacter>,
        character_index: u8,
    ) -> Result<()> {
        let profile = &mut ctx.accounts.player_profile;
        require!(
            character_index < MAX_CHARACTERS as u8,
            PlayLanaError::InvalidCharacterIndex
        );

        profile.preferred_character = character_index;
        msg!(
            "[PlayLana] Player {} preferred character: {}",
            ctx.accounts.player.key(),
            character_index
        );
        Ok(())
    }

    pub fn submit_match_result(
        ctx: Context<SubmitMatchResult>,
        match_data: SubmitMatchData,
    ) -> Result<()> {
        require!(
            match_data.players.len() >= MIN_PLAYERS_PER_MATCH,
            PlayLanaError::NotEnoughPlayers
        );
        require!(
            match_data.players.len() <= MAX_PLAYERS_PER_MATCH,
            PlayLanaError::TooManyPlayers
        );

        let winner_in_match = match_data
            .players
            .iter()
            .any(|p| p.wallet == match_data.winner);
        require!(winner_in_match, PlayLanaError::WinnerNotInMatch);

        let config = &mut ctx.accounts.config;
        let match_id = config.total_matches;

        let match_result = &mut ctx.accounts.match_result;
        let clock = Clock::get()?;

        match_result.match_id = match_id;
        match_result.winner = match_data.winner;
        match_result.timestamp = clock.unix_timestamp;
        match_result.submitted_by = ctx.accounts.authority.key();
        match_result.player_count = match_data.players.len() as u8;
        match_result.bump = ctx.bumps.match_result;

        for (i, player) in match_data.players.iter().enumerate() {
            require!(
                player.character_index < MAX_CHARACTERS as u8,
                PlayLanaError::InvalidCharacterIndex
            );

            match_result.players[i] = MatchPlayer {
                wallet: player.wallet,
                character_index: player.character_index,
                crown_wins: player.crown_wins,
            };
        }

        config.total_matches = config.total_matches.checked_add(1).unwrap_or(u64::MAX);

        msg!(
            "[PlayLana] Match {} recorded. Winner: {}",
            match_id,
            match_data.winner
        );
        Ok(())
    }

    pub fn update_player_stats(
        ctx: Context<UpdatePlayerStats>,
        crowns_earned: u8,
        won_match: bool,
    ) -> Result<()> {
        let profile = &mut ctx.accounts.player_profile;

        profile.total_crowns_earned = profile
            .total_crowns_earned
            .checked_add(crowns_earned as u64)
            .unwrap_or(u64::MAX);

        profile.total_matches_played = profile
            .total_matches_played
            .checked_add(1)
            .unwrap_or(u64::MAX);

        if won_match {
            profile.total_matches_won = profile
                .total_matches_won
                .checked_add(1)
                .unwrap_or(u64::MAX);
        }

        msg!(
            "[PlayLana] Updated stats for {}: +{} crowns, won={}",
            profile.wallet,
            crowns_earned,
            won_match
        );
        Ok(())
    }
}

// =============================================================================
// CONSTANTS
// =============================================================================

pub const MAX_CHARACTERS: usize = 20;
pub const MAX_CHARACTER_NAME_LEN: usize = 16;
pub const MIN_PLAYERS_PER_MATCH: usize = 2;
pub const MAX_PLAYERS_PER_MATCH: usize = 4;

pub const CONFIG_SEED: &[u8] = b"config";
pub const CHARACTER_REGISTRY_SEED: &[u8] = b"characters";
pub const PLAYER_PROFILE_SEED: &[u8] = b"profile";
pub const MATCH_RESULT_SEED: &[u8] = b"match";

// =============================================================================
// ACCOUNT STRUCTS
// =============================================================================

#[account]
pub struct Config {
    pub authority: Pubkey,
    pub total_matches: u64,
    pub total_players: u64,
    pub bump: u8,
}

impl Config {
    pub const SIZE: usize = 8 + 32 + 8 + 8 + 1;
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default)]
pub struct Character {
    pub index: u8,
    pub name: [u8; MAX_CHARACTER_NAME_LEN],
    pub active: bool,
}

impl Character {
    pub const SIZE: usize = 1 + MAX_CHARACTER_NAME_LEN + 1;
}

#[account]
pub struct CharacterRegistry {
    pub authority: Pubkey,
    pub character_count: u8,
    pub characters: [Character; MAX_CHARACTERS],
    pub bump: u8,
}

impl CharacterRegistry {
    pub const SIZE: usize = 8 + 32 + 1 + (Character::SIZE * MAX_CHARACTERS) + 1;
}

#[account]
pub struct PlayerProfile {
    pub wallet: Pubkey,
    pub total_crowns_earned: u64,
    pub total_matches_played: u64,
    pub total_matches_won: u64,
    pub preferred_character: u8,
    pub created_at: i64,
    pub bump: u8,
}

impl PlayerProfile {
    pub const SIZE: usize = 8 + 32 + 8 + 8 + 8 + 1 + 8 + 1;
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Default)]
pub struct MatchPlayer {
    pub wallet: Pubkey,
    pub character_index: u8,
    pub crown_wins: u8,
}

impl MatchPlayer {
    pub const SIZE: usize = 32 + 1 + 1;
}

#[account]
pub struct MatchResult {
    pub match_id: u64,
    pub winner: Pubkey,
    pub timestamp: i64,
    pub submitted_by: Pubkey,
    pub player_count: u8,
    pub players: [MatchPlayer; MAX_PLAYERS_PER_MATCH],
    pub bump: u8,
}

impl MatchResult {
    pub const SIZE: usize = 8 + 8 + 32 + 8 + 32 + 1 + (MatchPlayer::SIZE * MAX_PLAYERS_PER_MATCH) + 1;
}

// =============================================================================
// INSTRUCTION DATA STRUCTS
// =============================================================================

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct SubmitMatchData {
    pub winner: Pubkey,
    pub players: Vec<SubmitMatchPlayer>,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct SubmitMatchPlayer {
    pub wallet: Pubkey,
    pub character_index: u8,
    pub crown_wins: u8,
}

// =============================================================================
// CONTEXTS (Instructions)
// =============================================================================

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = authority,
        space = Config::SIZE,
        seeds = [CONFIG_SEED],
        bump
    )]
    pub config: Account<'info, Config>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RegisterCharacters<'info> {
    #[account(
        init_if_needed,
        payer = authority,
        space = CharacterRegistry::SIZE,
        seeds = [CHARACTER_REGISTRY_SEED],
        bump
    )]
    pub character_registry: Account<'info, CharacterRegistry>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = authority @ PlayLanaError::Unauthorized
    )]
    pub config: Account<'info, Config>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct CreatePlayerProfile<'info> {
    #[account(
        init,
        payer = payer,
        space = PlayerProfile::SIZE,
        seeds = [PLAYER_PROFILE_SEED, player.key().as_ref()],
        bump
    )]
    pub player_profile: Account<'info, PlayerProfile>,

    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump
    )]
    pub config: Account<'info, Config>,

    /// CHECK: The player wallet — doesn't need to sign since the backend
    /// can create profiles on behalf of users (gasless).
    pub player: UncheckedAccount<'info>,

    #[account(mut)]
    pub payer: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdatePreferredCharacter<'info> {
    #[account(
        mut,
        seeds = [PLAYER_PROFILE_SEED, player.key().as_ref()],
        bump = player_profile.bump
    )]
    pub player_profile: Account<'info, PlayerProfile>,

    /// CHECK: Player wallet (doesn't need to sign for gasless updates by backend)
    pub player: UncheckedAccount<'info>,

    pub authority: Signer<'info>,
}

#[derive(Accounts)]
#[instruction(match_data: SubmitMatchData)]
pub struct SubmitMatchResult<'info> {
    #[account(
        init,
        payer = authority,
        space = MatchResult::SIZE,
        seeds = [MATCH_RESULT_SEED, &config.total_matches.to_le_bytes()],
        bump
    )]
    pub match_result: Account<'info, MatchResult>,

    #[account(
        mut,
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = authority @ PlayLanaError::Unauthorized
    )]
    pub config: Account<'info, Config>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdatePlayerStats<'info> {
    #[account(
        mut,
        seeds = [PLAYER_PROFILE_SEED, player.key().as_ref()],
        bump = player_profile.bump
    )]
    pub player_profile: Account<'info, PlayerProfile>,

    #[account(
        seeds = [CONFIG_SEED],
        bump = config.bump,
        has_one = authority @ PlayLanaError::Unauthorized
    )]
    pub config: Account<'info, Config>,

    /// CHECK: Player wallet
    pub player: UncheckedAccount<'info>,

    pub authority: Signer<'info>,
}

// =============================================================================
// ERRORS
// =============================================================================

#[error_code]
pub enum PlayLanaError {
    #[msg("Too many characters in the registry")]
    TooManyCharacters,

    #[msg("Character name exceeds maximum length")]
    CharacterNameTooLong,

    #[msg("Invalid character index")]
    InvalidCharacterIndex,

    #[msg("Not enough players in the match")]
    NotEnoughPlayers,

    #[msg("Too many players in the match")]
    TooManyPlayers,

    #[msg("Winner is not in the match player list")]
    WinnerNotInMatch,

    #[msg("Unauthorized — only the program authority can call this")]
    Unauthorized,
}

// =============================================================================
// HELPERS
// =============================================================================

fn padded_string(input: &str, size: usize) -> [u8; MAX_CHARACTER_NAME_LEN] {
    let mut result = [0u8; MAX_CHARACTER_NAME_LEN];
    let bytes = input.as_bytes();
    let len = bytes.len().min(size);
    result[..len].copy_from_slice(&bytes[..len]);
    result
}
