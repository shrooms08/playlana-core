mod common;

use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{InstructionData, ToAccountMetas};
use solana_keypair::Keypair;
use solana_signer::Signer;

use common::{
    assert_anchor_error, config_pda, player_profile_pda, TestEnv, ERR_UNAUTHORIZED,
};

fn build_update_stats_ix(
    env: &TestEnv,
    authority_key: anchor_lang::prelude::Pubkey,
    player: anchor_lang::prelude::Pubkey,
    crowns_earned: u8,
    won_match: bool,
) -> Instruction {
    let (player_profile, _) = player_profile_pda(&env.program_id, &player);
    let (config, _) = config_pda(&env.program_id);
    Instruction {
        program_id: env.program_id,
        accounts: playlana_core::accounts::UpdatePlayerStats {
            player_profile,
            config,
            player,
            authority: authority_key,
        }
        .to_account_metas(None),
        data: playlana_core::instruction::UpdatePlayerStats {
            crowns_earned,
            won_match,
        }
        .data(),
    }
}

#[test]
fn test_update_stats_win() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    env.create_profile_for(&player);

    let ix = build_update_stats_ix(&env, env.authority.pubkey(), player, 3, true);
    env.send_as_authority(ix).expect("update stats");

    let prof = env.fetch_player_profile(&player);
    assert_eq!(prof.total_crowns_earned, 3);
    assert_eq!(prof.total_matches_played, 1);
    assert_eq!(prof.total_matches_won, 1);
}

#[test]
fn test_update_stats_loss() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    env.create_profile_for(&player);

    let ix = build_update_stats_ix(&env, env.authority.pubkey(), player, 1, false);
    env.send_as_authority(ix).expect("update stats");

    let prof = env.fetch_player_profile(&player);
    assert_eq!(prof.total_crowns_earned, 1);
    assert_eq!(prof.total_matches_played, 1);
    assert_eq!(prof.total_matches_won, 0);
}

#[test]
fn test_update_stats_accumulates() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    env.create_profile_for(&player);

    for (crowns, won) in [(2u8, true), (5u8, false), (1u8, true)] {
        let ix = build_update_stats_ix(&env, env.authority.pubkey(), player, crowns, won);
        env.send_as_authority(ix).expect("update stats");
    }

    let prof = env.fetch_player_profile(&player);
    assert_eq!(prof.total_crowns_earned, 2 + 5 + 1);
    assert_eq!(prof.total_matches_played, 3);
    assert_eq!(prof.total_matches_won, 2);
}

#[test]
fn test_update_stats_unauthorized_fails() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    env.create_profile_for(&player);

    let impostor = env.airdrop_new_keypair(1_000_000_000);
    let ix = build_update_stats_ix(&env, impostor.pubkey(), player, 1, true);
    let res = env.send_ix(ix, &impostor, &[]);
    assert_anchor_error(res, ERR_UNAUTHORIZED);
}
