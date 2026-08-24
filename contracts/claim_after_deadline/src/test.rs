#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, Ledger},
        token::{StellarAssetClient, TokenClient},
        Address, Env,
    };

    const ESCROW_ID: u64 = 1;
    const AMOUNT: i128 = 100_000_000;
    const DEADLINE: u64 = 1_000;

    struct Setup {
        env: Env,
        client: ClaimAfterDeadlineClient<'static>,
        token: Address,
        payer: Address,
        beneficiary: Address,
        contract: Address,
    }

    fn setup() -> Setup {
        let env = Env::default();
        env.mock_all_auths();

        let payer = Address::generate(&env);
        let beneficiary = Address::generate(&env);
        let issuer = Address::generate(&env);

        // Create a built-in Stellar Asset Contract for the test.
        let token = env.register_stellar_asset_contract(issuer.clone());

        // Mint test tokens to the payer.
        let asset_admin = StellarAssetClient::new(&env, &token);
        asset_admin.mint(&payer, &AMOUNT);

        // Register the escrow contract.
        let contract = env.register(ClaimAfterDeadline, ());

        let client = ClaimAfterDeadlineClient::new(&env, &contract);

        env.ledger().set_timestamp(100);

        Setup {
            env,
            client,
            token,
            payer,
            beneficiary,
            contract,
        }
    }

    /// Test 1: Happy path.
    /// The payer creates an escrow and the beneficiary successfully
    /// claims the funds after the deadline.
    #[test]
    fn happy_path_claim_after_deadline() {
        let setup = setup();

        setup.client.create_escrow(
            &ESCROW_ID,
            &setup.payer,
            &setup.beneficiary,
            &setup.token,
            &AMOUNT,
            &DEADLINE,
        );

        let token_client = TokenClient::new(&setup.env, &setup.token);

        assert_eq!(
            token_client.balance(&setup.payer),
            0
        );

        assert_eq!(
            token_client.balance(&setup.contract),
            AMOUNT
        );

        setup.env.ledger().set_timestamp(DEADLINE);

        let claimed = setup.client.claim_after_deadline(&ESCROW_ID);

        assert_eq!(claimed, AMOUNT);
        assert_eq!(
            token_client.balance(&setup.beneficiary),
            AMOUNT
        );
        assert_eq!(
            token_client.balance(&setup.contract),
            0
        );
    }

    /// Test 2: Edge case.
    /// A beneficiary cannot claim before the deadline.
    #[test]
    #[should_panic]
    fn rejects_claim_before_deadline() {
        let setup = setup();

        setup.client.create_escrow(
            &ESCROW_ID,
            &setup.payer,
            &setup.beneficiary,
            &setup.token,
            &AMOUNT,
            &DEADLINE,
        );

        // The ledger is still at timestamp 100, before deadline 1000.
        setup.client.claim_after_deadline(&ESCROW_ID);
    }

    /// Test 3: State verification.
    /// After creation, storage contains the exact escrow terms and
    /// the claimed flag remains false.
    #[test]
    fn verifies_escrow_state() {
        let setup = setup();

        setup.client.create_escrow(
            &ESCROW_ID,
            &setup.payer,
            &setup.beneficiary,
            &setup.token,
            &AMOUNT,
            &DEADLINE,
        );

        let escrow = setup.client.get_escrow(&ESCROW_ID);

        assert_eq!(escrow.payer, setup.payer);
        assert_eq!(escrow.beneficiary, setup.beneficiary);
        assert_eq!(escrow.token, setup.token);
        assert_eq!(escrow.amount, AMOUNT);
        assert_eq!(escrow.deadline, DEADLINE);
        assert!(!escrow.claimed);
    }

    /// Test 4: Invalid amount.
    /// An escrow cannot be created with zero tokens.
    #[test]
    #[should_panic]
    fn rejects_zero_amount() {
        let setup = setup();

        setup.client.create_escrow(
            &ESCROW_ID,
            &setup.payer,
            &setup.beneficiary,
            &setup.token,
            &0,
            &DEADLINE,
        );
    }

    /// Test 5: Duplicate escrow.
    /// An existing escrow ID cannot be overwritten.
    #[test]
    #[should_panic]
    fn rejects_duplicate_escrow() {
        let setup = setup();

        setup.client.create_escrow(
            &ESCROW_ID,
            &setup.payer,
            &setup.beneficiary,
            &setup.token,
            &AMOUNT,
            &DEADLINE,
        );

        setup.client.create_escrow(
            &ESCROW_ID,
            &setup.payer,
            &setup.beneficiary,
            &setup.token,
            &AMOUNT,
            &DEADLINE,
        );
    }
}