mod common;

use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{InstructionData, ToAccountMetas};
use solana_keypair::Keypair;
use solana_signer::Signer;

use common::{config_pda, player_profile_pda, TestEnv};

fn build_create_profile_ix(
    env: &TestEnv,
    player: anchor_lang::prelude::Pubkey,
    payer: anchor_lang::prelude::Pubkey,
) -> Instruction {
    let (player_profile, _) = player_profile_pda(&env.program_id, &player);
    let (config, _) = config_pda(&env.program_id);
    Instruction {
        program_id: env.program_id,
        accounts: playlana_core::accounts::CreatePlayerProfile {
            player_profile,
            config,
            player,
            payer,
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),
        data: playlana_core::instruction::CreatePlayerProfile {}.data(),
    }
}

#[test]
fn test_create_profile_happy_path() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    let ix = build_create_profile_ix(&env, player, env.authority.pubkey());
    env.send_as_authority(ix).expect("create profile");

    let profile = env.fetch_player_profile(&player);
    assert_eq!(profile.wallet, player);
    assert_eq!(profile.total_crowns_earned, 0);
    assert_eq!(profile.total_matches_played, 0);
    assert_eq!(profile.total_matches_won, 0);
    assert_eq!(profile.preferred_character, 0);
    assert!(profile.created_at >= 0);

    let (_, expected_bump) = player_profile_pda(&env.program_id, &player);
    assert_eq!(profile.bump, expected_bump);

    let cfg = env.fetch_config();
    assert_eq!(cfg.total_players, 1);
}

#[test]
fn test_create_profile_twice_fails() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    env.create_profile_for(&player);

    let ix = build_create_profile_ix(&env, player, env.authority.pubkey());
    let res = env.send_as_authority(ix);
    assert!(res.is_err(), "second create for same player should fail");
}

#[test]
fn test_create_two_profiles_increments_counter() {
    let mut env = TestEnv::new();
    env.initialize();

    let p1 = Keypair::new().pubkey();
    let p2 = Keypair::new().pubkey();
    env.create_profile_for(&p1);
    env.create_profile_for(&p2);

    let cfg = env.fetch_config();
    assert_eq!(cfg.total_players, 2);

    let prof1 = env.fetch_player_profile(&p1);
    let prof2 = env.fetch_player_profile(&p2);
    assert_eq!(prof1.wallet, p1);
    assert_eq!(prof2.wallet, p2);
}
