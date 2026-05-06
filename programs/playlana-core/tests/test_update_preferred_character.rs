mod common;

use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{InstructionData, ToAccountMetas};
use solana_keypair::Keypair;
use solana_signer::Signer;

use common::{assert_anchor_error, player_profile_pda, TestEnv, ERR_INVALID_CHARACTER_INDEX};

fn build_update_preferred_ix(
    env: &TestEnv,
    player: anchor_lang::prelude::Pubkey,
    character_index: u8,
) -> Instruction {
    let (player_profile, _) = player_profile_pda(&env.program_id, &player);
    Instruction {
        program_id: env.program_id,
        accounts: playlana_core::accounts::UpdatePreferredCharacter {
            player_profile,
            player,
            authority: env.authority.pubkey(),
        }
        .to_account_metas(None),
        data: playlana_core::instruction::UpdatePreferredCharacter { character_index }.data(),
    }
}

#[test]
fn test_update_preferred_happy_path() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    env.create_profile_for(&player);

    let ix = build_update_preferred_ix(&env, player, 5);
    env.send_as_authority(ix).expect("update preferred");

    let profile = env.fetch_player_profile(&player);
    assert_eq!(profile.preferred_character, 5);
}

#[test]
fn test_update_preferred_invalid_index_fails() {
    let mut env = TestEnv::new();
    env.initialize();

    let player = Keypair::new().pubkey();
    env.create_profile_for(&player);

    let ix = build_update_preferred_ix(&env, player, 20);
    let res = env.send_as_authority(ix);
    assert_anchor_error(res, ERR_INVALID_CHARACTER_INDEX);
}
