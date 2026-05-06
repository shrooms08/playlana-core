mod common;

use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{InstructionData, ToAccountMetas};
use solana_signer::Signer;

use common::{
    assert_anchor_error, character_registry_pda, config_pda, TestEnv, ERR_CHARACTER_NAME_TOO_LONG,
    ERR_TOO_MANY_CHARACTERS, ERR_UNAUTHORIZED,
};

fn build_register_ix(
    env: &TestEnv,
    authority_key: anchor_lang::prelude::Pubkey,
    names: Vec<String>,
) -> Instruction {
    let (character_registry, _) = character_registry_pda(&env.program_id);
    let (config, _) = config_pda(&env.program_id);
    Instruction {
        program_id: env.program_id,
        accounts: playlana_core::accounts::RegisterCharacters {
            character_registry,
            config,
            authority: authority_key,
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),
        data: playlana_core::instruction::RegisterCharacters {
            character_names: names,
        }
        .data(),
    }
}

#[test]
fn test_register_characters_happy_path() {
    let mut env = TestEnv::new();
    env.initialize();

    let names: Vec<String> = vec![
        "Hero".into(),
        "Ninja".into(),
        "Wizard".into(),
        "Knight".into(),
    ];
    let ix = build_register_ix(&env, env.authority.pubkey(), names.clone());
    env.send_as_authority(ix).expect("register should succeed");

    let reg = env.fetch_character_registry();
    assert_eq!(reg.authority, env.authority.pubkey());
    assert_eq!(reg.character_count, 4);

    for (i, name) in names.iter().enumerate() {
        let c = reg.characters[i];
        assert_eq!(c.index, i as u8);
        assert!(c.active);
        let stored = std::str::from_utf8(&c.name)
            .unwrap()
            .trim_end_matches('\0')
            .to_string();
        assert_eq!(&stored, name);
    }

    for i in 4..20 {
        assert!(!reg.characters[i].active);
    }
}

#[test]
fn test_register_characters_reregister_updates_count() {
    let mut env = TestEnv::new();
    env.initialize();

    let first: Vec<String> = vec!["A".into(), "B".into(), "C".into(), "D".into()];
    let ix = build_register_ix(&env, env.authority.pubkey(), first);
    env.send_as_authority(ix).expect("first register");

    let second: Vec<String> = (0..6).map(|i| format!("Char{}", i)).collect();
    let ix = build_register_ix(&env, env.authority.pubkey(), second);
    env.send_as_authority(ix).expect("second register");

    let reg = env.fetch_character_registry();
    assert_eq!(reg.character_count, 6);
    assert_eq!(reg.characters[0].index, 0);
    assert_eq!(reg.characters[5].index, 5);
}

#[test]
fn test_register_too_many_fails() {
    let mut env = TestEnv::new();
    env.initialize();

    let too_many: Vec<String> = (0..21).map(|i| format!("C{}", i)).collect();
    let ix = build_register_ix(&env, env.authority.pubkey(), too_many);
    let res = env.send_as_authority(ix);
    assert_anchor_error(res, ERR_TOO_MANY_CHARACTERS);
}

#[test]
fn test_register_long_name_fails() {
    let mut env = TestEnv::new();
    env.initialize();

    let names: Vec<String> = vec![
        "Hero".into(),
        "ThisNameIsWayTooLongForBuffer".into(),
        "Wizard".into(),
    ];
    let ix = build_register_ix(&env, env.authority.pubkey(), names);
    let res = env.send_as_authority(ix);
    assert_anchor_error(res, ERR_CHARACTER_NAME_TOO_LONG);
}

#[test]
fn test_register_unauthorized_fails() {
    let mut env = TestEnv::new();
    env.initialize();

    let impostor = env.airdrop_new_keypair(1_000_000_000);
    let names: Vec<String> = vec!["Hero".into()];
    let ix = build_register_ix(&env, impostor.pubkey(), names);
    let res = env.send_ix(ix, &impostor, &[]);
    assert_anchor_error(res, ERR_UNAUTHORIZED);
}

