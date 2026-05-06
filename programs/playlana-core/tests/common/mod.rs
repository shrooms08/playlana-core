#![allow(dead_code)]

use anchor_lang::prelude::*;
use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{AccountDeserialize, InstructionData, ToAccountMetas};
use litesvm::types::TransactionResult;
use litesvm::LiteSVM;
use solana_instruction::error::InstructionError;
use solana_keypair::Keypair;
use solana_message::{Message, VersionedMessage};
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;
use solana_transaction_error::TransactionError;

use playlana_core::{
    CharacterRegistry, Config, MatchResult, PlayerProfile, SubmitMatchData, SubmitMatchPlayer,
    CHARACTER_REGISTRY_SEED, CONFIG_SEED, MATCH_RESULT_SEED, PLAYER_PROFILE_SEED,
};

pub const ERR_TOO_MANY_CHARACTERS: u32 = 6000;
pub const ERR_CHARACTER_NAME_TOO_LONG: u32 = 6001;
pub const ERR_INVALID_CHARACTER_INDEX: u32 = 6002;
pub const ERR_NOT_ENOUGH_PLAYERS: u32 = 6003;
pub const ERR_TOO_MANY_PLAYERS: u32 = 6004;
pub const ERR_WINNER_NOT_IN_MATCH: u32 = 6005;
pub const ERR_UNAUTHORIZED: u32 = 6006;

pub struct TestEnv {
    pub svm: LiteSVM,
    pub authority: Keypair,
    pub program_id: Pubkey,
}

impl TestEnv {
    pub fn new() -> Self {
        let program_id = playlana_core::ID;
        let authority = Keypair::new();
        let mut svm = LiteSVM::new();
        let bytes = include_bytes!("../../../../target/deploy/playlana_core.so");
        svm.add_program(program_id, bytes).unwrap();
        svm.airdrop(&authority.pubkey(), 10_000_000_000).unwrap();
        Self {
            svm,
            authority,
            program_id,
        }
    }

    pub fn send_ix(
        &mut self,
        ix: Instruction,
        fee_payer: &Keypair,
        extra_signers: &[&Keypair],
    ) -> TransactionResult {
        let blockhash = self.svm.latest_blockhash();
        let msg = Message::new_with_blockhash(&[ix], Some(&fee_payer.pubkey()), &blockhash);
        let mut signers: Vec<&Keypair> = Vec::with_capacity(1 + extra_signers.len());
        signers.push(fee_payer);
        for s in extra_signers {
            if s.pubkey() != fee_payer.pubkey() {
                signers.push(*s);
            }
        }
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &signers).unwrap();
        self.svm.send_transaction(tx)
    }

    pub fn send_as_authority(&mut self, ix: Instruction) -> TransactionResult {
        let authority = self.authority.insecure_clone();
        self.send_ix(ix, &authority, &[])
    }

    pub fn initialize(&mut self) {
        let (config, _) = config_pda(&self.program_id);
        let ix = Instruction {
            program_id: self.program_id,
            accounts: playlana_core::accounts::Initialize {
                config,
                authority: self.authority.pubkey(),
                system_program: anchor_lang::system_program::ID,
            }
            .to_account_metas(None),
            data: playlana_core::instruction::Initialize {}.data(),
        };
        self.send_as_authority(ix).expect("initialize");
    }

    pub fn register_default_characters(&mut self) {
        let names: Vec<String> = vec![
            "Hero".into(),
            "Ninja".into(),
            "Wizard".into(),
            "Knight".into(),
        ];
        let (character_registry, _) = character_registry_pda(&self.program_id);
        let (config, _) = config_pda(&self.program_id);
        let ix = Instruction {
            program_id: self.program_id,
            accounts: playlana_core::accounts::RegisterCharacters {
                character_registry,
                config,
                authority: self.authority.pubkey(),
                system_program: anchor_lang::system_program::ID,
            }
            .to_account_metas(None),
            data: playlana_core::instruction::RegisterCharacters {
                character_names: names,
            }
            .data(),
        };
        self.send_as_authority(ix).expect("register_characters");
    }

    pub fn create_profile_for(&mut self, player: &Pubkey) {
        let (player_profile, _) = player_profile_pda(&self.program_id, player);
        let (config, _) = config_pda(&self.program_id);
        let ix = Instruction {
            program_id: self.program_id,
            accounts: playlana_core::accounts::CreatePlayerProfile {
                player_profile,
                config,
                player: *player,
                payer: self.authority.pubkey(),
                system_program: anchor_lang::system_program::ID,
            }
            .to_account_metas(None),
            data: playlana_core::instruction::CreatePlayerProfile {}.data(),
        };
        self.send_as_authority(ix).expect("create_player_profile");
    }

    pub fn fetch_config(&self) -> Config {
        let (pk, _) = config_pda(&self.program_id);
        let acct = self.svm.get_account(&pk).expect("config account missing");
        Config::try_deserialize(&mut acct.data.as_slice()).expect("decode Config")
    }

    pub fn fetch_character_registry(&self) -> CharacterRegistry {
        let (pk, _) = character_registry_pda(&self.program_id);
        let acct = self.svm.get_account(&pk).expect("registry missing");
        CharacterRegistry::try_deserialize(&mut acct.data.as_slice())
            .expect("decode CharacterRegistry")
    }

    pub fn fetch_player_profile(&self, player: &Pubkey) -> PlayerProfile {
        let (pk, _) = player_profile_pda(&self.program_id, player);
        let acct = self.svm.get_account(&pk).expect("profile missing");
        PlayerProfile::try_deserialize(&mut acct.data.as_slice()).expect("decode PlayerProfile")
    }

    pub fn fetch_match_result(&self, match_id: u64) -> MatchResult {
        let (pk, _) = match_result_pda(&self.program_id, match_id);
        let acct = self.svm.get_account(&pk).expect("match missing");
        MatchResult::try_deserialize(&mut acct.data.as_slice()).expect("decode MatchResult")
    }

    pub fn match_result_exists(&self, match_id: u64) -> bool {
        let (pk, _) = match_result_pda(&self.program_id, match_id);
        self.svm.get_account(&pk).is_some()
    }

    pub fn airdrop_new_keypair(&mut self, lamports: u64) -> Keypair {
        let kp = Keypair::new();
        self.svm.airdrop(&kp.pubkey(), lamports).unwrap();
        kp
    }
}

pub fn config_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[CONFIG_SEED], program_id)
}

pub fn character_registry_pda(program_id: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[CHARACTER_REGISTRY_SEED], program_id)
}

pub fn player_profile_pda(program_id: &Pubkey, player: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[PLAYER_PROFILE_SEED, player.as_ref()], program_id)
}

pub fn match_result_pda(program_id: &Pubkey, match_id: u64) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[MATCH_RESULT_SEED, &match_id.to_le_bytes()], program_id)
}

pub fn assert_anchor_error(res: TransactionResult, expected_code: u32) {
    match res {
        Ok(_) => panic!(
            "expected transaction failure with code {}, got success",
            expected_code
        ),
        Err(fail) => match fail.err {
            TransactionError::InstructionError(_, InstructionError::Custom(code)) => {
                assert_eq!(
                    code, expected_code,
                    "wrong error code. logs: {:?}",
                    fail.meta.logs
                );
            }
            other => panic!(
                "expected Custom({}), got {:?} (logs: {:?})",
                expected_code, other, fail.meta.logs
            ),
        },
    }
}

pub fn expect_failure(res: TransactionResult) -> TransactionError {
    match res {
        Ok(_) => panic!("expected failure, got success"),
        Err(fail) => fail.err,
    }
}

pub fn make_submit_match_player(
    wallet: Pubkey,
    character_index: u8,
    crown_wins: u8,
) -> SubmitMatchPlayer {
    SubmitMatchPlayer {
        wallet,
        character_index,
        crown_wins,
    }
}

pub fn submit_match_ix(
    env: &TestEnv,
    match_id: u64,
    winner: Pubkey,
    players: Vec<SubmitMatchPlayer>,
) -> Instruction {
    let (match_result, _) = match_result_pda(&env.program_id, match_id);
    let (config, _) = config_pda(&env.program_id);
    Instruction {
        program_id: env.program_id,
        accounts: playlana_core::accounts::SubmitMatchResult {
            match_result,
            config,
            authority: env.authority.pubkey(),
            system_program: anchor_lang::system_program::ID,
        }
        .to_account_metas(None),
        data: playlana_core::instruction::SubmitMatchResult {
            match_data: SubmitMatchData { winner, players },
        }
        .data(),
    }
}
