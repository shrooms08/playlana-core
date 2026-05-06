mod common;

use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{InstructionData, ToAccountMetas};
use solana_signer::Signer;

use common::{config_pda, TestEnv};

#[test]
fn test_initialize_happy_path() {
    let mut env = TestEnv::new();
    env.initialize();

    let cfg = env.fetch_config();
    assert_eq!(cfg.authority, env.authority.pubkey());
    assert_eq!(cfg.total_matches, 0);
    assert_eq!(cfg.total_players, 0);

    let (_, expected_bump) = config_pda(&env.program_id);
    assert_eq!(cfg.bump, expected_bump);
}

#[test]
fn test_initialize_twice_fails() {
    let mut env = TestEnv::new();
    env.initialize();

    let (config, _) = config_pda(&env.program_id);
    let ix = Instruction {
        program_id: env.program_id,
        accounts: playlana_core::accounts::Initialize {
            config,
            authority: env.authority.pubkey(),
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),
        data: playlana_core::instruction::Initialize {}.data(),
    };
    let res = env.send_as_authority(ix);
    assert!(res.is_err(), "second initialize should fail (account exists)");
}
