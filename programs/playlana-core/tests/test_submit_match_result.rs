mod common;

use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{InstructionData, ToAccountMetas};
use playlana_core::{SubmitMatchData, SubmitMatchPlayer};
use solana_keypair::Keypair;
use solana_signer::Signer;

use common::{
    assert_anchor_error, config_pda, make_submit_match_player, match_result_pda, submit_match_ix,
    TestEnv, ERR_INVALID_CHARACTER_INDEX, ERR_NOT_ENOUGH_PLAYERS, ERR_TOO_MANY_PLAYERS,
    ERR_UNAUTHORIZED, ERR_WINNER_NOT_IN_MATCH,
};

fn four_players() -> (
    Vec<SubmitMatchPlayer>,
    anchor_lang::prelude::Pubkey,
    Vec<anchor_lang::prelude::Pubkey>,
) {
    let wallets: Vec<_> = (0..4).map(|_| Keypair::new().pubkey()).collect();
    let players = vec![
        make_submit_match_player(wallets[0], 0, 5),
        make_submit_match_player(wallets[1], 1, 2),
        make_submit_match_player(wallets[2], 2, 1),
        make_submit_match_player(wallets[3], 3, 0),
    ];
    let winner = wallets[0];
    (players, winner, wallets)
}

#[test]
fn test_submit_match_happy_path() {
    let mut env = TestEnv::new();
    env.initialize();
    env.register_default_characters();

    let (players, winner, wallets) = four_players();
    let ix = submit_match_ix(&env, 0, winner, players.clone());
    env.send_as_authority(ix).expect("submit match");

    let result = env.fetch_match_result(0);
    assert_eq!(result.match_id, 0);
    assert_eq!(result.winner, winner);
    assert_eq!(result.submitted_by, env.authority.pubkey());
    assert_eq!(result.player_count, 4);
    assert!(result.timestamp >= 0);

    for i in 0..4 {
        assert_eq!(result.players[i].wallet, wallets[i]);
        assert_eq!(result.players[i].character_index, i as u8);
        assert_eq!(result.players[i].crown_wins, players[i].crown_wins);
    }

    let (_, expected_bump) = match_result_pda(&env.program_id, 0);
    assert_eq!(result.bump, expected_bump);

    let cfg = env.fetch_config();
    assert_eq!(cfg.total_matches, 1);
}

#[test]
fn test_submit_two_matches_derives_new_pda() {
    let mut env = TestEnv::new();
    env.initialize();
    env.register_default_characters();

    let (players_a, winner_a, _) = four_players();
    env.send_as_authority(submit_match_ix(&env, 0, winner_a, players_a))
        .expect("match 0");

    let (players_b, winner_b, _) = four_players();
    env.send_as_authority(submit_match_ix(&env, 1, winner_b, players_b))
        .expect("match 1");

    assert!(env.match_result_exists(0));
    assert!(env.match_result_exists(1));

    let m0 = env.fetch_match_result(0);
    let m1 = env.fetch_match_result(1);
    assert_eq!(m0.match_id, 0);
    assert_eq!(m1.match_id, 1);

    let cfg = env.fetch_config();
    assert_eq!(cfg.total_matches, 2);
}

#[test]
fn test_submit_too_few_players_fails() {
    let mut env = TestEnv::new();
    env.initialize();
    env.register_default_characters();

    let wallet = Keypair::new().pubkey();
    let players = vec![make_submit_match_player(wallet, 0, 5)];
    let ix = submit_match_ix(&env, 0, wallet, players);
    let res = env.send_as_authority(ix);
    assert_anchor_error(res, ERR_NOT_ENOUGH_PLAYERS);
}

#[test]
fn test_submit_too_many_players_fails() {
    let mut env = TestEnv::new();
    env.initialize();
    env.register_default_characters();

    let wallets: Vec<_> = (0..5).map(|_| Keypair::new().pubkey()).collect();
    let players: Vec<_> = wallets
        .iter()
        .enumerate()
        .map(|(i, w)| make_submit_match_player(*w, i as u8, 1))
        .collect();
    let ix = submit_match_ix(&env, 0, wallets[0], players);
    let res = env.send_as_authority(ix);
    assert_anchor_error(res, ERR_TOO_MANY_PLAYERS);
}

#[test]
fn test_submit_winner_not_in_match_fails() {
    let mut env = TestEnv::new();
    env.initialize();
    env.register_default_characters();

    let (players, _, _) = four_players();
    let outside_winner = Keypair::new().pubkey();
    let ix = submit_match_ix(&env, 0, outside_winner, players);
    let res = env.send_as_authority(ix);
    assert_anchor_error(res, ERR_WINNER_NOT_IN_MATCH);
}

#[test]
fn test_submit_invalid_character_index_fails() {
    let mut env = TestEnv::new();
    env.initialize();
    env.register_default_characters();

    let wallets: Vec<_> = (0..2).map(|_| Keypair::new().pubkey()).collect();
    let players = vec![
        make_submit_match_player(wallets[0], 20, 1),
        make_submit_match_player(wallets[1], 1, 0),
    ];
    let ix = submit_match_ix(&env, 0, wallets[0], players);
    let res = env.send_as_authority(ix);
    assert_anchor_error(res, ERR_INVALID_CHARACTER_INDEX);
}

#[test]
fn test_submit_unauthorized_fails() {
    let mut env = TestEnv::new();
    env.initialize();
    env.register_default_characters();

    let impostor = env.airdrop_new_keypair(1_000_000_000);
    let (players, winner, _) = four_players();

    let (match_result, _) = match_result_pda(&env.program_id, 0);
    let (config, _) = config_pda(&env.program_id);
    let ix = Instruction {
        program_id: env.program_id,
        accounts: playlana_core::accounts::SubmitMatchResult {
            match_result,
            config,
            authority: impostor.pubkey(),
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),
        data: playlana_core::instruction::SubmitMatchResult {
            match_data: SubmitMatchData { winner, players },
        }
        .data(),
    };

    let res = env.send_ix(ix, &impostor, &[]);
    assert_anchor_error(res, ERR_UNAUTHORIZED);
}
