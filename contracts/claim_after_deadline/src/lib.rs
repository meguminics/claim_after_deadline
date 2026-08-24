#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype,
    token::TokenClient,
    Address, Env,
};

/// Storage key for an individual escrow.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Escrow(u64),
}

/// Data stored for each payment escrow.
#[contracttype]
#[derive(Clone)]
pub struct Escrow {
    pub payer: Address,
    pub beneficiary: Address,
    pub token: Address,
    pub amount: i128,
    pub deadline: u64,
    pub claimed: bool,
}

/// Explicit contract errors make frontend failures easier to interpret.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    EscrowAlreadyExists = 1,
    EscrowNotFound = 2,
    InvalidAmount = 3,
    InvalidDeadline = 4,
    DeadlineNotReached = 5,
    AlreadyClaimed = 6,
}

#[contract]
pub struct ClaimAfterDeadline;

#[contractimpl]
impl ClaimAfterDeadline {
    /// Creates a new escrow and immediately moves the agreed tokens
    /// from the payer into this contract.
    ///
    /// The payer must authorize the transaction. Once the transfer
    /// succeeds, the funds remain controlled by the escrow contract
    /// until the beneficiary claims them after the deadline.
    pub fn create_escrow(
        env: Env,
        escrow_id: u64,
        payer: Address,
        beneficiary: Address,
        token: Address,
        amount: i128,
        deadline: u64,
    ) -> Result<(), Error> {
        let key = DataKey::Escrow(escrow_id);

        // Prevent accidental replacement of an existing escrow.
        if env.storage().persistent().has(&key) {
            return Err(Error::EscrowAlreadyExists);
        }

        // The escrow must contain a positive amount.
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        // The deadline must be in the future when the escrow is created.
        if deadline <= env.ledger().timestamp() {
            return Err(Error::InvalidDeadline);
        }

        // Require the payer's authorization before moving their funds.
        payer.require_auth();

        // Use Stellar's standard token interface so this works with
        // Stellar Asset Contracts and other SEP-41 compatible tokens.
        let token_client = TokenClient::new(&env, &token);

        // Move funds from the payer into the Soroban contract.
        token_client.transfer(
            &payer,
            &env.current_contract_address(),
            &amount,
        );

        let escrow = Escrow {
            payer,
            beneficiary,
            token,
            amount,
            deadline,
            claimed: false,
        };

        // Persist the escrow terms on-chain.
        env.storage().persistent().set(&key, &escrow);

        Ok(())
    }

    /// Allows the beneficiary to claim an escrow after its deadline.
    ///
    /// The contract checks the current Stellar ledger timestamp, so
    /// neither party can manually override the deadline.
    pub fn claim_after_deadline(
        env: Env,
        escrow_id: u64,
    ) -> Result<i128, Error> {
        let key = DataKey::Escrow(escrow_id);

        let mut escrow: Escrow = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::EscrowNotFound)?;

        // Prevent a second claim from draining the same escrow.
        if escrow.claimed {
            return Err(Error::AlreadyClaimed);
        }

        // The beneficiary must authorize their own claim.
        escrow.beneficiary.require_auth();

        // The Stellar ledger timestamp is the source of truth.
        if env.ledger().timestamp() < escrow.deadline {
            return Err(Error::DeadlineNotReached);
        }

        let token_client = TokenClient::new(&env, &escrow.token);

        // Transfer the locked amount from the contract to the beneficiary.
        token_client.transfer(
            &env.current_contract_address(),
            &escrow.beneficiary,
            &escrow.amount,
        );

        // Mark the escrow as claimed only after the transfer succeeds.
        escrow.claimed = true;
        env.storage().persistent().set(&key, &escrow);

        // Emit an event that the frontend can use for transaction history.
        env.events().publish(
            ("claimed", escrow_id),
            (
                escrow.beneficiary.clone(),
                escrow.amount,
            ),
        );

        Ok(escrow.amount)
    }

    /// Returns the stored escrow information.
    ///
    /// This is read-only and gives the frontend everything needed to
    /// render the escrow status.
    pub fn get_escrow(
        env: Env,
        escrow_id: u64,
    ) -> Result<Escrow, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Escrow(escrow_id))
            .ok_or(Error::EscrowNotFound)
    }
}