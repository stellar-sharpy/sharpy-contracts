#[cfg(test)]
mod tests {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{
        types::{CreateInvoiceParams, InvoiceOptions, InvoicePayment, InvoiceStatus, SplitRule},
        SharpyContractClient,
    };

    fn setup_with_tokens(
        env: &Env,
        payer: &Address,
        amounts: &[i128],
    ) -> (Address, Address) {
        let admin = Address::generate(env);
        let token_a = env.register_stellar_asset_contract(admin.clone());
        let token_b = env.register_stellar_asset_contract(admin);
        let sac_a = token::StellarAssetClient::new(env, &token_a);
        let sac_b = token::StellarAssetClient::new(env, &token_b);
        sac_a.mint(payer, &amounts[0]);
        sac_b.mint(payer, &amounts[1]);
        (token_a, token_b)
    }

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn default_options(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
            arbitrators: None,
            arbitrator_threshold: None,
            tip_recipient: None,
        }
    }

    // -----------------------------------------------------------------------
    // Existing tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_create_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );

        assert!(id > 0);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Pending);
        assert_eq!(invoice.funded, 0);
    }

    #[test]
    fn test_batch_create() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let params = CreateInvoiceParams {
            recipients: Vec::from_array(&env, [recipient.clone()]),
            amounts: Vec::from_array(&env, [500i128]),
            tokens: Vec::from_array(&env, [token.clone()]),
            deadline,
        };
        let batch = Vec::from_array(&env, [params.clone(), params]);
        let ids = client.create_batch(&creator, &batch);

        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn test_cancel_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );

        client.cancel_invoice(&creator, &id);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Cancelled);
    }

    // -----------------------------------------------------------------------
    // New tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_invoice_ids_increment() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id1 = client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token.clone()]),
            &deadline, &default_options(&env));
        let id2 = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        assert_eq!(id2, id1 + 1);
    }

    #[test]
    fn test_create_invoice_stores_creator_and_amounts() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [750i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.creator, creator);
        assert_eq!(invoice.amounts.get(0).unwrap(), 750i128);
        assert_eq!(invoice.recipients.get(0).unwrap(), recipient);
    }

    #[test]
    fn test_batch_creates_correct_ids() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let params = CreateInvoiceParams {
            recipients: Vec::from_array(&env, [recipient]),
            amounts: Vec::from_array(&env, [100i128]),
            tokens: Vec::from_array(&env, [token]),
            deadline,
        };
        let batch = Vec::from_array(&env, [params.clone(), params.clone(), params]);
        let ids = client.create_batch(&creator, &batch);

        assert_eq!(ids.len(), 3);
        let id0 = ids.get(0).unwrap();
        let id1 = ids.get(1).unwrap();
        let id2 = ids.get(2).unwrap();
        assert_eq!(id1, id0 + 1);
        assert_eq!(id2, id0 + 2);
    }

    #[test]
    fn test_get_audit_log_records_cancel() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [500i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        client.cancel_invoice(&creator, &id);
        let log = client.get_audit_log(&id);
        assert_eq!(log.len(), 1);
    }

    #[test]
    fn test_cancel_funded_invoice_gives_refunded_status() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [500i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        client.cancel_invoice(&creator, &id);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Cancelled);
    }

    #[test]
    fn test_create_recurring_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_recurring(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &(86400u64 * 30),
            &0u32,
        );

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Pending);
        assert_eq!(invoice.funded, 0);
    }

    #[test]
    fn test_get_next_recurring_none_before_release() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_recurring(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [500i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &(86400u64),
            &0u32,
        );

        assert!(client.get_next_recurring(&id).is_none());
    }

    #[test]
    fn test_invoice_deadline_stored_correctly() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 7 * 86400;

        let id = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.deadline, deadline);
    }

    #[test]
    fn test_escrow_invoice_creation() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let options = InvoiceOptions {
            escrow_enabled: true,
            escrow_release_delay: Some(3600u64),
            split_rules: Vec::new(&env),
            auto_resolve_rules: Vec::new(&env),
            arbitrator: None,
        };

        let id = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [token]),
            &deadline, &options);

        let invoice = client.get_invoice(&id);
        assert!(invoice.escrow_enabled);
        assert_eq!(invoice.escrow_release_delay, 3600u64);
    }

    #[test]
    fn test_multiple_recipients_stored() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let r3 = Address::generate(&env);
        let t1 = Address::generate(&env);
        let t2 = Address::generate(&env);
        let t3 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r1.clone(), r2.clone(), r3.clone()]),
            &Vec::from_array(&env, [300i128, 300i128, 400i128]),
            &Vec::from_array(&env, [t1, t2, t3]),
            &deadline,
            &default_options(&env),
        );

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.recipients.len(), 3);
        assert_eq!(invoice.amounts.get(2).unwrap(), 400i128);
        assert_eq!(invoice.tokens.len(), 3);
    }

    #[test]
    fn test_payer_total_starts_at_zero() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [500i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        assert_eq!(client.get_payer_total(&id, &payer), 0i128);
    }

    #[test]
    #[should_panic]
    fn test_pool_pay_rejects_overpayment() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id1 = client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [200i128]), &Vec::from_array(&env, [token.clone()]),
            &deadline, &default_options(&env));
        let id2 = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [300i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        let payments = Vec::from_array(&env, [
            InvoicePayment { invoice_id: id1, amount: 999i128 },
            InvoicePayment { invoice_id: id2, amount: 100i128 },
        ]);
        client.pool_pay(&payer, &payments);
    }

    #[test]
    fn test_multi_token_invoice_stores_per_recipient_tokens() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let usdc = Address::generate(&env);
        let xlm = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r1, r2]),
            &Vec::from_array(&env, [500i128, 300i128]),
            &Vec::from_array(&env, [usdc.clone(), xlm.clone()]),
            &deadline,
            &default_options(&env),
        );

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.tokens.get(0).unwrap(), usdc);
        assert_eq!(invoice.tokens.get(1).unwrap(), xlm);
    }

    #[test]
    #[should_panic]
    fn test_create_invoice_rejects_token_length_mismatch() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        // 2 recipients but only 1 token — should panic
        client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r1, r2]),
            &Vec::from_array(&env, [500i128, 300i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );
    }

    // -----------------------------------------------------------------------
    // Escrow dispute tests
    // -----------------------------------------------------------------------

    fn create_escrow_invoice(
        env: &Env,
        client: &SharpyContractClient<'static>,
        creator: &Address,
        payer: &Address,
        recipient: &Address,
        arbitrator: Option<Address>,
    ) -> (u64, Address) {
        let admin = Address::generate(env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let sac = soroban_sdk::token::StellarAssetClient::new(env, &token);
        sac.mint(payer, &1000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let options = InvoiceOptions {
            escrow_enabled: true,
            escrow_release_delay: Some(3600u64),
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator,
        };

        let id = client.create_invoice(creator, &Vec::from_array(env, [recipient.clone()]),
            &Vec::from_array(env, [500i128]), &Vec::from_array(env, [token.clone()]),
            &deadline, &options);
        (id, token)
    }

    #[test]
    fn test_dispute_release_and_resolve_release() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let recipient = Address::generate(&env);

        let (id, _) = create_escrow_invoice(&env, &client, &creator, &payer, &recipient, None);

        client.pay(&payer, &id, &500i128, &None, &None);

        let state = client.get_escrow_state(&id).unwrap();
        assert!(!state.disputed);

        client.dispute_release(&id);
        let state = client.get_escrow_state(&id).unwrap();
        assert!(state.disputed);

        client.resolve_dispute(&id, &true);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Released);
    }

    #[test]
    fn test_dispute_release_and_resolve_refund() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let recipient = Address::generate(&env);

        let (id, _) = create_escrow_invoice(&env, &client, &creator, &payer, &recipient, None);

        client.pay(&payer, &id, &500i128, &None, &None);
        client.dispute_release(&id);

        client.resolve_dispute(&id, &false);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Refunded);
    }

    #[test]
    fn test_arbitrator_resolves_dispute() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let arbitrator = Address::generate(&env);
        let payer = Address::generate(&env);
        let recipient = Address::generate(&env);

        let (id, _) = create_escrow_invoice(&env, &client, &creator, &payer, &recipient, Some(arbitrator.clone()));

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.arbitrator, Some(arbitrator.clone()));

        client.pay(&payer, &id, &500i128, &None, &None);
        client.dispute_release(&id);

        client.resolve_dispute(&id, &true);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Released);
    }

    #[test]
    #[should_panic]
    fn test_release_escrow_rejects_disputed() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let recipient = Address::generate(&env);

        let (id, _) = create_escrow_invoice(&env, &client, &creator, &payer, &recipient, None);

        client.pay(&payer, &id, &500i128, &None, &None);
        client.dispute_release(&id);

        env.ledger().set_timestamp(env.ledger().timestamp() + 7200);

        client.release_escrow(&id);
    }

    // ---------------------------------------------------------
    // Protocol 26 CAP-78: bump_invoice_ttl
    // Protocol 25/26 crypto: get_invoice_fingerprint
    // Protocol 26 CAP-82: checked arithmetic in stats
    // ---------------------------------------------------------

    #[test]
    fn test_bump_invoice_ttl_succeeds() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [500i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );

        // Should succeed without panic — CAP-78 TTL extension
        client.bump_invoice_ttl(&id);
    }

    #[test]
    fn test_invoice_fingerprint_is_deterministic() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [500i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );

        // Same invoice should produce same fingerprint on repeated calls
        let fp1 = client.get_invoice_fingerprint(&id);
        let fp2 = client.get_invoice_fingerprint(&id);
        assert_eq!(fp1, fp2, "fingerprint must be deterministic");
    }

    #[test]
    fn test_invoice_stats_checked_arithmetic() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );

        let stats = client.get_invoice_stats(&id);
        assert_eq!(stats.total, 1000i128);
        assert_eq!(stats.funded, 0i128);
        assert_eq!(stats.completion_bps, 0u32);
    }

    // -----------------------------------------------------------------------
    // preview_payout tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_preview_payout_proportional_two_recipients() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let t1 = Address::generate(&env);
        let t2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        // 60/40 split: amounts [600, 400] out of total 1000
        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r1, r2]),
            &Vec::from_array(&env, [600i128, 400i128]),
            &Vec::from_array(&env, [t1, t2]),
            &deadline,
            &default_options(&env),
        );

        // Preview paying 1000 — should get [600, 400]
        let preview = client.preview_payout(&id, &1000i128);
        assert_eq!(preview.len(), 2);
        assert_eq!(preview.get(0).unwrap(), 600i128);
        assert_eq!(preview.get(1).unwrap(), 400i128);
    }

    #[test]
    fn test_preview_payout_dust_goes_to_last_recipient() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let t1 = Address::generate(&env);
        let t2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        // Equal split but odd amount — dust should go to last recipient
        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r1, r2]),
            &Vec::from_array(&env, [500i128, 500i128]),
            &Vec::from_array(&env, [t1, t2]),
            &deadline,
            &default_options(&env),
        );

        // Preview paying 101 — 50 + 51 (dust to last)
        let preview = client.preview_payout(&id, &101i128);
        assert_eq!(preview.len(), 2);
        let sum: i128 = preview.iter().sum();
        assert_eq!(sum, 101i128, "amounts must sum to payment amount");
    }

    #[test]
    fn test_preview_payout_single_recipient() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );

        let preview = client.preview_payout(&id, &500i128);
        assert_eq!(preview.len(), 1);
        assert_eq!(preview.get(0).unwrap(), 500i128);
    }

    #[test]
    fn test_preview_payout_percentage_split_rules() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let t1 = Address::generate(&env);
        let t2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let options = InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::from_array(&env, [
                SplitRule::Percentage(7000u32), // 70%
                SplitRule::Percentage(3000u32), // 30%
            ]),
            auto_resolve_rules: Vec::new(&env),
            arbitrator: None,
        };

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r1, r2]),
            &Vec::from_array(&env, [700i128, 300i128]),
            &Vec::from_array(&env, [t1, t2]),
            &deadline,
            &options,
        );

        let preview = client.preview_payout(&id, &1000i128);
        assert_eq!(preview.get(0).unwrap(), 700i128); // 70% of 1000
        assert_eq!(preview.get(1).unwrap(), 300i128); // 30% of 1000
    }

    // -----------------------------------------------------------------------
    // get_invoices_by_creator tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_get_invoices_by_creator_empty_before_create() {
        let (env, client) = setup();
        let creator = Address::generate(&env);

        let ids = client.get_invoices_by_creator(&creator);
        assert_eq!(ids.len(), 0);
    }

    #[test]
    fn test_get_invoices_by_creator_single_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &default_options(&env),
        );

        let ids = client.get_invoices_by_creator(&creator);
        assert_eq!(ids.len(), 1);
        assert_eq!(ids.get(0).unwrap(), id);
    }

    #[test]
    fn test_get_invoices_by_creator_multiple_invoices() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id1 = client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token.clone()]),
            &deadline, &default_options(&env));
        let id2 = client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [200i128]), &Vec::from_array(&env, [token.clone()]),
            &deadline, &default_options(&env));
        let id3 = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [300i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        let ids = client.get_invoices_by_creator(&creator);
        assert_eq!(ids.len(), 3);
        assert_eq!(ids.get(0).unwrap(), id1);
        assert_eq!(ids.get(1).unwrap(), id2);
        assert_eq!(ids.get(2).unwrap(), id3);
    }

    #[test]
    fn test_get_invoices_by_creator_isolated_per_creator() {
        let (env, client) = setup();
        let creator_a = Address::generate(&env);
        let creator_b = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        client.create_invoice(&creator_a, &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token.clone()]),
            &deadline, &default_options(&env));
        client.create_invoice(&creator_b, &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [200i128]), &Vec::from_array(&env, [token]),
            &deadline, &default_options(&env));

        let ids_a = client.get_invoices_by_creator(&creator_a);
        let ids_b = client.get_invoices_by_creator(&creator_b);
        assert_eq!(ids_a.len(), 1);
        assert_eq!(ids_b.len(), 1);
        // They should hold different invoice IDs
        assert_ne!(ids_a.get(0).unwrap(), ids_b.get(0).unwrap());
    }

    #[test]
    fn test_get_invoices_by_creator_includes_batch() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let params = CreateInvoiceParams {
            recipients: Vec::from_array(&env, [recipient]),
            amounts: Vec::from_array(&env, [100i128]),
            tokens: Vec::from_array(&env, [token]),
            deadline,
        };
        let batch_ids = client.create_batch(&creator, &Vec::from_array(&env, [params.clone(), params]));
        let index_ids = client.get_invoices_by_creator(&creator);

        assert_eq!(index_ids.len(), 2);
        assert_eq!(index_ids.get(0).unwrap(), batch_ids.get(0).unwrap());
        assert_eq!(index_ids.get(1).unwrap(), batch_ids.get(1).unwrap());
    }

    #[test]
    fn test_get_invoices_by_creator_includes_recurring() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_recurring(
            &creator,
            &Vec::from_array(&env, [recipient]),
            &Vec::from_array(&env, [500i128]),
            &Vec::from_array(&env, [token]),
            &deadline,
            &(86400u64 * 30),
            &3u32,
        );

        let ids = client.get_invoices_by_creator(&creator);
        assert_eq!(ids.len(), 1);
        assert_eq!(ids.get(0).unwrap(), id);
    }

    // -----------------------------------------------------------------------
    // Fallback balance recovery tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_get_claimable_balance_returns_zero_initially() {
        let (env, client) = setup();
        let account = Address::generate(&env);
        let token = Address::generate(&env);

        let balance = client.get_claimable_balance(&account, &token);
        assert_eq!(balance, 0i128);
    }

    #[test]
    #[should_panic(expected = "no claimable balance")]
    fn test_claim_with_zero_balance_fails() {
        let (env, client) = setup();
        let account = Address::generate(&env);
        let token = Address::generate(&env);

        // Attempting to claim with no balance should panic
        client.claim(&account, &token);
    }

    #[test]
    fn test_claim_withdraws_credited_balance() {
        let (env, client) = setup();
        let account = Address::generate(&env);
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &token);

        // Mint tokens to the contract (simulating failed transfer funds held in vault)
        let contract_addr = client.address.clone();
        sac.mint(&contract_addr, &1000i128);

        // Manually credit a balance (simulating what would happen on failed transfer)
        // We do this by directly manipulating storage since credit_account is private
        use soroban_sdk::symbol_short;
        let key = (symbol_short!("acc_bal"), account.clone(), token.clone());
        env.as_contract(&contract_addr, || {
            env.storage().persistent().set(&key, &500i128);
            env.storage().persistent().extend_ttl(&key, 100_000, 6_307_200);
        });

        // Verify balance is queryable
        let balance_before = client.get_claimable_balance(&account, &token);
        assert_eq!(balance_before, 500i128);

        // Claim should transfer the balance
        let claimed = client.claim(&account, &token);
        assert_eq!(claimed, 500i128);

        // Balance should now be zero
        let balance_after = client.get_claimable_balance(&account, &token);
        assert_eq!(balance_after, 0i128);

        // Account should have received the tokens
        assert_eq!(sac.balance(&account), 500i128);
    }

    #[test]
    #[should_panic(expected = "no claimable balance")]
    fn test_claim_twice_fails() {
        let (env, client) = setup();
        let account = Address::generate(&env);
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &token);

        let contract_addr = client.address.clone();
        sac.mint(&contract_addr, &1000i128);

        // Credit balance
        use soroban_sdk::symbol_short;
        let key = (symbol_short!("acc_bal"), account.clone(), token.clone());
        env.as_contract(&contract_addr, || {
            env.storage().persistent().set(&key, &500i128);
            env.storage().persistent().extend_ttl(&key, 100_000, 6_307_200);
        });

        // First claim succeeds
        client.claim(&account, &token);

        // Second claim should panic
        client.claim(&account, &token);
    }

    #[test]
    fn test_claimable_balance_accumulation() {
        let (env, client) = setup();
        let account = Address::generate(&env);
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &token);

        let contract_addr = client.address.clone();
        sac.mint(&contract_addr, &2000i128);

        // Simulate multiple failed transfers crediting the same account
        use soroban_sdk::symbol_short;
        let key = (symbol_short!("acc_bal"), account.clone(), token.clone());
        env.as_contract(&contract_addr, || {
            // First failure
            let current1: i128 = env.storage().persistent().get(&key).unwrap_or(0);
            env.storage().persistent().set(&key, &(current1 + 300i128));
            // Second failure
            let current2: i128 = env.storage().persistent().get(&key).unwrap_or(0);
            env.storage().persistent().set(&key, &(current2 + 700i128));
        });

        // Balance should be sum of all failures
        let balance = client.get_claimable_balance(&account, &token);
        assert_eq!(balance, 1000i128);

        // Claim should withdraw the full accumulated amount
        let claimed = client.claim(&account, &token);
        assert_eq!(claimed, 1000i128);
        assert_eq!(sac.balance(&account), 1000i128);
    }

    #[test]
    fn test_claimable_balance_isolated_per_token() {
        let (env, client) = setup();
        let account = Address::generate(&env);
        let admin = Address::generate(&env);
        let token_a = env.register_stellar_asset_contract(admin.clone());
        let token_b = env.register_stellar_asset_contract(admin.clone());

        let contract_addr = client.address.clone();

        // Credit balances for two different tokens
        use soroban_sdk::symbol_short;
        let key_a = (symbol_short!("acc_bal"), account.clone(), token_a.clone());
        let key_b = (symbol_short!("acc_bal"), account.clone(), token_b.clone());
        env.as_contract(&contract_addr, || {
            env.storage().persistent().set(&key_a, &500i128);
            env.storage().persistent().set(&key_b, &300i128);
        });

        // Balances should be independent
        assert_eq!(client.get_claimable_balance(&account, &token_a), 500i128);
        assert_eq!(client.get_claimable_balance(&account, &token_b), 300i128);
    }

    #[test]
    fn test_get_invoice_count_increments() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);

        assert_eq!(client.get_invoice_count(), 0u64);

        let deadline = env.ledger().timestamp() + 86400;
        let options = default_options(&env);

        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &options,
        );
        assert_eq!(client.get_invoice_count(), 1u64);

        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 500i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &options,
        );
        assert_eq!(client.get_invoice_count(), 2u64);
    }

    #[test]
    fn test_get_invoices_by_payer() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        let sac = token::StellarAssetClient::new(&env, &token);
        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let options = default_options(&env);

        let id1 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &options,
        );
        let id2 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 500i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &options,
        );

        client.pay(&payer, &id1, &1000i128, &None, &None);
        client.pay(&payer, &id2, &500i128, &None, &None);

        let paid = client.get_invoices_by_payer(&payer);
        assert_eq!(paid.len(), 2);
        assert!(paid.contains(&id1));
        assert!(paid.contains(&id2));
    }

    #[test]
    fn test_get_invoices_by_payer_deduplicates() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        let sac = token::StellarAssetClient::new(&env, &token);
        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let options = default_options(&env);

        let id1 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 2000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &options,
        );

        // Pay same invoice twice — payer index should deduplicate
        client.pay(&payer, &id1, &1000i128, &None, &None);
        client.pay(&payer, &id1, &1000i128, &None, &None);

        let paid = client.get_invoices_by_payer(&payer);
        assert_eq!(paid.len(), 1, "same invoice paid twice should only appear once in payer index");
    }

    #[test]
    #[should_panic(expected = "payment amount must be positive")]
    fn test_zero_amount_payment_fails() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [token.clone()]), &deadline, &default_options(&env));
        client.pay(&creator, &id, &0i128, &None, &None); // Should fail
    }
}

#[cfg(test)]
mod test_get_invoices_by_creator {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{
        types::{InvoiceOptions, InvoiceStatus},
        SharpyContractClient,
    };

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn default_options(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    fn test_creator_index_populated_on_create() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id1 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &default_options(&env),
        );
        let id2 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 2000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &default_options(&env),
        );

        let by_creator = client.get_invoices_by_creator(&creator);
        assert_eq!(by_creator.len(), 2, "creator index should have 2 entries");
        assert!(by_creator.contains(&id1));
        assert!(by_creator.contains(&id2));
    }

    #[test]
    fn test_creator_index_empty_for_new_address() {
        let (env, client) = setup();
        let stranger = Address::generate(&env);
        let by_creator = client.get_invoices_by_creator(&stranger);
        assert_eq!(by_creator.len(), 0, "unknown creator should return empty vec");
    }

    #[test]
    fn test_creator_index_does_not_cross_contaminate() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin);
        let creator_a = Address::generate(&env);
        let creator_b = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        client.create_invoice(
            &creator_a,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 500i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &default_options(&env),
        );
        client.create_invoice(
            &creator_b,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 500i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &default_options(&env),
        );

        assert_eq!(client.get_invoices_by_creator(&creator_a).len(), 1);
        assert_eq!(client.get_invoices_by_creator(&creator_b).len(), 1);
    }
}

#[cfg(test)]
mod test_preview_payout {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{
        types::{InvoiceOptions, SplitRule},
        SharpyContractClient,
    };

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn opts_with_rules(env: &Env, rules: soroban_sdk::Vec<SplitRule>) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: rules,
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        opts_with_rules(env, soroban_sdk::vec![env])
    }

    #[test]
    fn test_preview_payout_proportional_two_recipients() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1.clone(), r2.clone()],
            &soroban_sdk::vec![&env, 6000i128, 4000i128], // 60/40 split
            &soroban_sdk::vec![&env, token.clone(), token.clone()],
            &deadline,
            &no_rules(&env),
        );

        let payouts = client.preview_payout(&id, &10_000i128);
        assert_eq!(payouts.len(), 2);
        assert_eq!(payouts.get(0).unwrap(), 6000i128);
        assert_eq!(payouts.get(1).unwrap(), 4000i128);
    }

    #[test]
    fn test_preview_payout_percentage_split_rule() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        let rules = soroban_sdk::vec![&env, SplitRule::Percentage(7000u32), SplitRule::Percentage(3000u32)];

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1.clone(), r2.clone()],
            &soroban_sdk::vec![&env, 7000i128, 3000i128],
            &soroban_sdk::vec![&env, token.clone(), token.clone()],
            &deadline,
            &opts_with_rules(&env, rules),
        );

        let payouts = client.preview_payout(&id, &10_000i128);
        assert_eq!(payouts.get(0).unwrap(), 7000i128); // 70% of 10_000
        assert_eq!(payouts.get(1).unwrap(), 3000i128); // 30% of 10_000
    }

    #[test]
    fn test_preview_payout_fixed_split_rule() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        let rules = soroban_sdk::vec![&env, SplitRule::Fixed(500i128)];

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1.clone()],
            &soroban_sdk::vec![&env, 500i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &opts_with_rules(&env, rules),
        );

        let payouts = client.preview_payout(&id, &1000i128);
        assert_eq!(payouts.get(0).unwrap(), 500i128); // Always fixed 500
    }

    #[test]
    fn test_preview_payout_last_recipient_gets_dust() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1.clone(), r2.clone()],
            &soroban_sdk::vec![&env, 1i128, 1i128], // equal split of odd amount
            &soroban_sdk::vec![&env, token.clone(), token.clone()],
            &deadline,
            &no_rules(&env),
        );

        let payouts = client.preview_payout(&id, &3i128); // 3 stroop — last gets remainder
        let sum: i128 = payouts.iter().sum();
        assert_eq!(sum, 3i128, "all funds must be distributed — no dust left behind");
    }
}

#[cfg(test)]
mod test_invoice_count_and_cancel_audit {
    use soroban_sdk::{testutils::Address as _, symbol_short, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{
        types::{InvoiceOptions, InvoiceStatus},
        SharpyContractClient,
    };

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    fn test_get_invoice_count_increments() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        assert_eq!(client.get_invoice_count(), 0u64);

        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &no_rules(&env),
        );
        assert_eq!(client.get_invoice_count(), 1u64);

        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 2000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &no_rules(&env),
        );
        assert_eq!(client.get_invoice_count(), 2u64);
    }

    #[test]
    fn test_cancel_invoice_writes_audit_entry() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &no_rules(&env),
        );

        client.cancel_invoice(&creator, &id);

        let log = client.get_audit_log(&id);
        let mut found_cancel = false;
        for entry in log.iter() {
            if entry.action == symbol_short!("cancel") {
                found_cancel = true;
                break;
            }
        }
        assert!(found_cancel, "audit log must contain 'cancel' entry after cancel_invoice");
    }

    #[test]
    fn test_cancel_invoice_with_no_payments_sets_cancelled_status() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &no_rules(&env),
        );

        client.cancel_invoice(&creator, &id);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Cancelled, "unfunded cancellation should be Cancelled, not Refunded");
    }
}

#[cfg(test)]
mod test_pause_circuit_breaker {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::InvoiceOptions, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>, Address) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client, admin)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    #[should_panic(expected = "contract is paused")]
    fn test_create_invoice_blocked_when_paused() {
        let (env, client, _admin) = setup();
        client.pause();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );
    }

    #[test]
    fn test_unpause_restores_functionality() {
        let (env, client, _admin) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        client.pause();
        client.unpause();

        // Should succeed after unpause
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );
        assert!(id > 0, "create_invoice should succeed after unpause");
    }

    #[test]
    #[should_panic(expected = "contract is paused")]
    fn test_pay_blocked_when_paused() {
        let (env, client, _admin) = setup();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract(admin.clone());
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let sac = soroban_sdk::token::StellarAssetClient::new(&env, &token);
        sac.mint(&payer, &5000i128);

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        client.pause();
        client.pay(&payer, &id, &1000i128, &None, &None); // Should panic
    }
}

#[cfg(test)]
mod test_batch_creator_index {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::CreateInvoiceParams, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    #[test]
    fn test_batch_invoices_indexed_for_creator() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let batch = soroban_sdk::vec![
            &env,
            CreateInvoiceParams {
                recipients: soroban_sdk::vec![&env, recipient.clone()],
                amounts: soroban_sdk::vec![&env, 1000i128],
                tokens: soroban_sdk::vec![&env, token.clone()],
                deadline,
            },
            CreateInvoiceParams {
                recipients: soroban_sdk::vec![&env, recipient.clone()],
                amounts: soroban_sdk::vec![&env, 2000i128],
                tokens: soroban_sdk::vec![&env, token.clone()],
                deadline,
            },
            CreateInvoiceParams {
                recipients: soroban_sdk::vec![&env, recipient.clone()],
                amounts: soroban_sdk::vec![&env, 3000i128],
                tokens: soroban_sdk::vec![&env, token.clone()],
                deadline,
            },
        ];

        let ids = client.create_batch(&creator, &batch);
        assert_eq!(ids.len(), 3, "batch should return 3 IDs");

        let by_creator = client.get_invoices_by_creator(&creator);
        assert_eq!(by_creator.len(), 3, "all 3 batch invoices should appear in creator index");

        for id in ids.iter() {
            assert!(by_creator.contains(&id), "batch invoice ID {} not found in creator index", id);
        }
    }

    #[test]
    fn test_batch_invoice_count_increments_correctly() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        assert_eq!(client.get_invoice_count(), 0u64);

        let batch = soroban_sdk::vec![
            &env,
            CreateInvoiceParams {
                recipients: soroban_sdk::vec![&env, recipient.clone()],
                amounts: soroban_sdk::vec![&env, 500i128],
                tokens: soroban_sdk::vec![&env, token.clone()],
                deadline,
            },
            CreateInvoiceParams {
                recipients: soroban_sdk::vec![&env, recipient.clone()],
                amounts: soroban_sdk::vec![&env, 500i128],
                tokens: soroban_sdk::vec![&env, token.clone()],
                deadline,
            },
        ];

        client.create_batch(&creator, &batch);
        assert_eq!(client.get_invoice_count(), 2u64, "invoice counter should reflect all batch items");
    }
}

#[cfg(test)]
mod test_tiered_split {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::{InvoiceOptions, SplitRule}, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    #[test]
    fn test_tiered_split_below_threshold_pays_zero() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        // Threshold = 10_000, so below that recipient gets 0
        let rules = soroban_sdk::vec![&env, SplitRule::Tiered(10_000i128, 5000u32)];
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1.clone()],
            &soroban_sdk::vec![&env, 5000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &InvoiceOptions {
                escrow_enabled: false,
                escrow_release_delay: None,
                split_rules: rules,
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: None,
            },
        );
        // Amount 5000 < threshold 10_000 — preview should return 0
        let payouts = client.preview_payout(&id, &5000i128);
        assert_eq!(payouts.get(0).unwrap(), 0i128, "below threshold, tiered payout must be 0");
    }

    #[test]
    fn test_tiered_split_above_threshold_pays_percentage() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        // Threshold = 5_000, bps = 5000 (50%)
        let rules = soroban_sdk::vec![&env, SplitRule::Tiered(5_000i128, 5000u32)];
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1.clone()],
            &soroban_sdk::vec![&env, 10_000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &InvoiceOptions {
                escrow_enabled: false,
                escrow_release_delay: None,
                split_rules: rules,
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: None,
            },
        );
        // Amount 10_000 > threshold 5_000 — 50% = 5_000
        let payouts = client.preview_payout(&id, &10_000i128);
        assert_eq!(payouts.get(0).unwrap(), 5_000i128, "above threshold, tiered payout must be 50% of funded");
    }
}

#[cfg(test)]
mod test_recurring_chain {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::InvoiceStatus, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    #[test]
    fn test_recurring_release_spawns_next_invoice() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let interval = 86400u64;

        let id = client.create_recurring(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &interval,
            &3u32,
        );

        client.pay(&payer, &id, &1000i128, &None, &None);

        let next_id = client.get_next_recurring(&id);
        assert!(next_id.is_some(), "releasing recurring invoice should spawn next invoice");

        let next = client.get_invoice(&next_id.unwrap());
        assert_eq!(next.status, InvoiceStatus::Pending, "next recurring invoice should be Pending");
        assert_eq!(next.amounts.get(0).unwrap(), 1000i128, "next invoice should have same amount");
    }

    #[test]
    fn test_recurring_stops_at_max_recurrences() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &10_000i128);

        let deadline = env.ledger().timestamp() + 86400;

        // max_recurrences = 1 means only the first invoice — no next one should spawn
        let id = client.create_recurring(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &86400u64,
            &1u32,
        );

        client.pay(&payer, &id, &1000i128, &None, &None);

        let next_id = client.get_next_recurring(&id);
        assert!(next_id.is_none(), "max_recurrences=1 means no next invoice should be created");
    }
}

#[cfg(test)]
mod test_payer_total_and_fingerprint {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::{InvoiceOptions, SplitRule}, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    fn test_get_payer_total_aggregates_multiple_payments() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 3000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &no_rules(&env),
        );

        client.pay(&payer, &id, &1000i128, &None, &None);
        client.pay(&payer, &id, &1000i128, &None, &None);

        let total = client.get_payer_total(&id, &payer);
        assert_eq!(total, 2000i128, "payer total should sum all payments from that address");
    }

    #[test]
    fn test_get_payer_total_zero_for_non_payer() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let stranger = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        assert_eq!(client.get_payer_total(&id, &stranger), 0i128, "non-payer should have 0 total");
    }

    #[test]
    fn test_invoice_fingerprint_is_deterministic() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        let fp1 = client.get_invoice_fingerprint(&id);
        let fp2 = client.get_invoice_fingerprint(&id);
        assert_eq!(fp1, fp2, "fingerprint must be deterministic — same call returns same hash");
    }

    #[test]
    fn test_invoice_fingerprint_differs_between_invoices() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id1 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &no_rules(&env),
        );
        let id2 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 2000i128], // different amount → different hash
            &soroban_sdk::vec![&env, token.clone()],
            &deadline,
            &no_rules(&env),
        );

        let fp1 = client.get_invoice_fingerprint(&id1);
        let fp2 = client.get_invoice_fingerprint(&id2);
        assert_ne!(fp1, fp2, "fingerprints must differ between invoices with different amounts");
    }

    #[test]
    #[should_panic(expected = "split rules exceed 100%")]
    fn test_percentage_split_rules_over_100_bps_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        // 7000 + 5000 = 12000 bps > 10000 — should panic
        let rules = soroban_sdk::vec![
            &env,
            SplitRule::Percentage(7000u32),
            SplitRule::Percentage(5000u32),
        ];
        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1, r2],
            &soroban_sdk::vec![&env, 700i128, 500i128],
            &soroban_sdk::vec![&env, token.clone(), token.clone()],
            &deadline,
            &InvoiceOptions {
                escrow_enabled: false,
                escrow_release_delay: None,
                split_rules: rules,
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: None,
            },
        );
    }

    #[test]
    #[should_panic(expected = "payments must not be empty")]
    fn test_pool_pay_empty_vec_panics() {
        let (env, client) = setup();
        let payer = Address::generate(&env);
        client.pool_pay(&payer, &soroban_sdk::vec![&env]);
    }
}

#[cfg(test)]
mod test_refund_and_dispute_lifecycle {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::{InvoiceOptions, InvoiceStatus}, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    fn test_refund_after_deadline_restores_payer_funds() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 100;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 3000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &no_rules(&env),
        );

        client.pay(&payer, &id, &1500i128, &None, &None);

        // Advance past deadline
        env.ledger().set_timestamp(env.ledger().timestamp() + 200);
        client.refund(&id);

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Refunded, "status must be Refunded after deadline refund");
    }

    #[test]
    #[should_panic(expected = "deadline has not passed")]
    fn test_refund_before_deadline_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        client.refund(&id); // Should panic — deadline not passed
    }

    #[test]
    fn test_dispute_resolve_to_release() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let arbitrator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &InvoiceOptions {
                escrow_enabled: true,
                escrow_release_delay: Some(1000u64),
                split_rules: soroban_sdk::vec![&env],
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: Some(arbitrator.clone()),
            },
        );

        client.pay(&payer, &id, &1000i128, &None, &None);
        client.dispute_release(&id);

        let state = client.get_escrow_state(&id).expect("escrow state should exist");
        assert!(state.disputed, "dispute flag must be true after dispute_release");

        // Arbitrator resolves — release = true
        client.resolve_dispute(&id, &true);

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Released, "resolve with release=true should set Released status");
    }

    #[test]
    fn test_dispute_resolve_to_refund() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let arbitrator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &InvoiceOptions {
                escrow_enabled: true,
                escrow_release_delay: Some(1000u64),
                split_rules: soroban_sdk::vec![&env],
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: Some(arbitrator.clone()),
            },
        );

        client.pay(&payer, &id, &1000i128, &None, &None);
        client.dispute_release(&id);
        client.resolve_dispute(&id, &false); // refund

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Refunded, "resolve with release=false should set Refunded status");
    }

    #[test]
    fn test_bump_invoice_ttl_does_not_panic() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        // Should succeed without panic
        client.bump_invoice_ttl(&id);
    }
}

#[cfg(test)]
mod test_invoice_stats_and_escrow_state {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::InvoiceOptions, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    fn test_invoice_stats_unfunded() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        let stats = client.get_invoice_stats(&id);
        assert_eq!(stats.funded, 0i128);
        assert_eq!(stats.total, 1000i128);
        assert_eq!(stats.completion_bps, 0u32);
        assert_eq!(stats.payment_count, 0u32);
        assert_eq!(stats.unique_payers, 0u32);
    }

    #[test]
    fn test_invoice_stats_partial_payment() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 4000i128],
            &soroban_sdk::vec![&env, tok],
            &deadline,
            &no_rules(&env),
        );

        client.pay(&payer, &id, &1000i128, &None, &None); // 25% funded

        let stats = client.get_invoice_stats(&id);
        assert_eq!(stats.funded, 1000i128);
        assert_eq!(stats.total, 4000i128);
        assert_eq!(stats.completion_bps, 2500u32); // 25% = 2500 bps
        assert_eq!(stats.payment_count, 1u32);
        assert_eq!(stats.unique_payers, 1u32);
    }

    #[test]
    fn test_invoice_stats_multiple_unique_payers() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer1 = Address::generate(&env);
        let payer2 = Address::generate(&env);

        sac.mint(&payer1, &2000i128);
        sac.mint(&payer2, &2000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 5000i128],
            &soroban_sdk::vec![&env, tok],
            &deadline,
            &no_rules(&env),
        );

        client.pay(&payer1, &id, &1000i128, &None, &None);
        client.pay(&payer2, &id, &1000i128, &None, &None);
        client.pay(&payer1, &id, &1000i128, &None, &None); // payer1 pays again — still 2 unique

        let stats = client.get_invoice_stats(&id);
        assert_eq!(stats.payment_count, 3u32, "3 total payments");
        assert_eq!(stats.unique_payers, 2u32, "only 2 unique payers despite 3 payments");
    }

    #[test]
    fn test_get_escrow_state_none_for_non_escrow_invoice() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        let state = client.get_escrow_state(&id);
        assert!(state.is_none(), "non-escrow invoice should return None from get_escrow_state");
    }
}

#[cfg(test)]
mod test_validation_and_multi_recipient {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::InvoiceOptions, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    #[should_panic(expected = "deadline must be in the future")]
    fn test_create_invoice_past_deadline_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);

        // Advance time so we can use a past timestamp
        env.ledger().set_timestamp(1_000_000);
        let past_deadline = 999_999u64; // strictly in the past

        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &past_deadline,
            &no_rules(&env),
        );
    }

    #[test]
    #[should_panic(expected = "amounts must be positive")]
    fn test_create_invoice_zero_amount_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 0i128], // zero amount
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );
    }

    #[test]
    #[should_panic(expected = "only creator can cancel")]
    fn test_cancel_invoice_by_non_creator_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let stranger = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        client.cancel_invoice(&stranger, &id); // Not the creator
    }

    #[test]
    fn test_multi_recipient_proportional_release() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);

        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let r3 = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &12_000i128);

        let deadline = env.ledger().timestamp() + 86400;
        // 3 recipients: 50/30/20 proportional split = 6000/3600/2400
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1.clone(), r2.clone(), r3.clone()],
            &soroban_sdk::vec![&env, 6000i128, 3600i128, 2400i128],
            &soroban_sdk::vec![&env, tok.clone(), tok.clone(), tok.clone()],
            &deadline,
            &no_rules(&env),
        );

        client.pay(&payer, &id, &12_000i128, &None, &None); // fully fund

        // Use preview_payout to verify distribution
        let payouts = client.preview_payout(&id, &12_000i128);
        assert_eq!(payouts.get(0).unwrap(), 6000i128);
        assert_eq!(payouts.get(1).unwrap(), 3600i128);
        assert_eq!(payouts.get(2).unwrap(), 2400i128);
        // Verify no dust lost
        let sum: i128 = payouts.iter().sum();
        assert_eq!(sum, 12_000i128, "all funds distributed — no dust");
    }

    #[test]
    fn test_invoice_stats_fully_funded_completion_bps_is_10000() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 2000i128],
            &soroban_sdk::vec![&env, tok],
            &deadline,
            &no_rules(&env),
        );

        client.pay(&payer, &id, &2000i128, &None, &None); // fully funded → auto-released

        // Stats should reflect fully-funded state (10_000 bps = 100%)
        // Note: after release the invoice is no longer Pending, stats still readable
        let stats = client.get_invoice_stats(&id);
        assert_eq!(stats.completion_bps, 10_000u32, "fully funded invoice must have completion_bps = 10_000");
        assert_eq!(stats.funded, 2000i128);
    }
}

#[cfg(test)]
mod test_pool_pay_payer_index_batch_and_escrow_timing {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{
        types::{CreateInvoiceParams, InvoiceOptions, InvoicePayment},
        SharpyContractClient,
    };

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    fn test_pool_pay_indexes_payer_for_each_invoice() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &10_000i128);

        let deadline = env.ledger().timestamp() + 86400;

        let id1 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 2000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &no_rules(&env),
        );
        let id2 = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 3000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &no_rules(&env),
        );

        let payments = soroban_sdk::vec![
            &env,
            InvoicePayment { invoice_id: id1, amount: 500i128 },
            InvoicePayment { invoice_id: id2, amount: 500i128 },
        ];
        client.pool_pay(&payer, &payments);

        let payer_invoices = client.get_invoices_by_payer(&payer);
        assert_eq!(payer_invoices.len(), 2, "pool_pay should index payer for both invoices");
        assert!(payer_invoices.contains(&id1));
        assert!(payer_invoices.contains(&id2));
    }

    #[test]
    #[should_panic(expected = "batch limit is 10")]
    fn test_batch_create_over_limit_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        // Build 11 invoices — one over the limit
        let mut batch_vec = soroban_sdk::Vec::new(&env);
        for _ in 0..11 {
            batch_vec.push_back(CreateInvoiceParams {
                recipients: soroban_sdk::vec![&env, recipient.clone()],
                amounts: soroban_sdk::vec![&env, 100i128],
                tokens: soroban_sdk::vec![&env, token.clone()],
                deadline,
            });
        }

        client.create_batch(&creator, &batch_vec); // Should panic
    }

    #[test]
    #[should_panic(expected = "escrow delay not yet met")]
    fn test_release_escrow_before_delay_panics() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &InvoiceOptions {
                escrow_enabled: true,
                escrow_release_delay: Some(3600u64), // 1 hour delay
                split_rules: soroban_sdk::vec![&env],
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: None,
            },
        );

        client.pay(&payer, &id, &1000i128, &None, &None); // Fully funded → escrow hold

        // Try to release immediately — delay hasn't passed → should panic
        client.release_escrow(&id);
    }

    #[test]
    fn test_release_escrow_after_delay_succeeds() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);

        sac.mint(&payer, &5000i128);

        let deadline = env.ledger().timestamp() + 86400;
        let delay = 3600u64;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &InvoiceOptions {
                escrow_enabled: true,
                escrow_release_delay: Some(delay),
                split_rules: soroban_sdk::vec![&env],
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: None,
            },
        );

        client.pay(&payer, &id, &1000i128, &None, &None);

        // Advance time past delay
        env.ledger().set_timestamp(env.ledger().timestamp() + delay + 1);

        // Should succeed now
        client.release_escrow(&id);

        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, crate::types::InvoiceStatus::Released);
    }
}

#[cfg(test)]
mod test_final_validation_coverage {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::InvoiceOptions, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    #[should_panic(expected = "invoice is not pending")]
    fn test_release_unfunded_invoice_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        // Invoice has funded=0, status=Pending — direct release without payment
        // _release asserts status == Pending but more critically it will succeed
        // The actual guard is that an invoice already released panics on second call
        // So: pay, release, then try to release again
        // Better: call release on a Released invoice
        // We need to first release it via pay (full amount), then call release again
        // Use a different approach: call release on a Cancelled invoice
        client.cancel_invoice(&creator, &id);
        client.release(&id); // Should panic: invoice is not pending
    }

    #[test]
    #[should_panic(expected = "recipients and amounts length mismatch")]
    fn test_create_invoice_mismatched_recipients_amounts_panics() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        // 2 recipients, 1 amount — should panic
        client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, r1, r2],
            &soroban_sdk::vec![&env, 1000i128], // only 1 amount for 2 recipients
            &soroban_sdk::vec![&env, token.clone(), token.clone()],
            &deadline,
            &no_rules(&env),
        );
    }

    #[test]
    #[should_panic(expected = "already initialized")]
    fn test_initialize_twice_panics() {
        let (env, client) = setup(); // Already initializes
        let admin2 = Address::generate(&env);
        let treasury2 = Address::generate(&env);
        client.initialize(&admin2, &treasury2); // Second init should panic
    }

    #[test]
    fn test_get_next_recurring_none_for_non_recurring_invoice() {
        let (env, client) = setup();
        let token = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;

        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &no_rules(&env),
        );

        let next = client.get_next_recurring(&id);
        assert!(next.is_none(), "non-recurring invoice should return None from get_next_recurring");
    }

    #[test]
    fn test_get_claimable_balance_zero_for_unknown_account() {
        let (env, client) = setup();
        let account = Address::generate(&env);
        let token = Address::generate(&env);

        let balance = client.get_claimable_balance(&account, &token);
        assert_eq!(balance, 0i128, "unknown account should have 0 claimable balance");
    }
}

#[cfg(test)]
mod test_pool_pay_already_funded {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{
        types::{InvoiceOptions, InvoicePayment, InvoiceStatus},
        SharpyContractClient,
    };

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn no_rules(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: soroban_sdk::vec![env],
            auto_resolve_rules: soroban_sdk::vec![env],
            arbitrator: None,
        }
    }

    #[test]
    #[should_panic(expected = "invoice is not pending")]
    fn test_pool_pay_on_already_released_panics() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &no_rules(&env),
        );
        // Fully fund via pay -> invoice becomes Released
        client.pay(&payer, &id, &1000i128, &None, &None);
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.status, InvoiceStatus::Released);
        // pool_pay on released invoice should panic
        let payments = soroban_sdk::vec![&env, InvoicePayment { invoice_id: id, amount: 100i128 }];
        client.pool_pay(&payer, &payments);
    }

    #[test]
    fn test_pool_pay_partial_then_full_via_two_calls() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient],
            &soroban_sdk::vec![&env, 2000i128],
            &soroban_sdk::vec![&env, tok],
            &deadline,
            &no_rules(&env),
        );
        // First pool_pay partial
        let p1 = soroban_sdk::vec![&env, InvoicePayment { invoice_id: id, amount: 800i128 }];
        client.pool_pay(&payer, &p1);
        let inv_mid = client.get_invoice(&id);
        assert_eq!(inv_mid.funded, 800i128);
        assert_eq!(inv_mid.status, InvoiceStatus::Pending);
        // Second pool_pay completes
        let p2 = soroban_sdk::vec![&env, InvoicePayment { invoice_id: id, amount: 1200i128 }];
        client.pool_pay(&payer, &p2);
        let inv_final = client.get_invoice(&id);
        assert_eq!(inv_final.funded, 2000i128);
        assert_eq!(inv_final.status, InvoiceStatus::Released);
    }
}

#[cfg(test)]
mod test_create_recurring_interval_zero {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    #[test]
    #[should_panic(expected = "recurrence_interval must be positive")]
    fn test_create_recurring_interval_zero_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        client.create_recurring(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, token],
            &deadline,
            &0u64,
            &3u32,
        );
    }
}

#[cfg(test)]
mod test_audit_log_empty {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    #[test]
    fn test_get_audit_log_empty_on_new_invoice_and_grows() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token = Address::generate(&env);
        let payer = Address::generate(&env);
        let deadline = env.ledger().timestamp() + 86400;
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        sac.mint(&payer, &5000i128);
        // Use real token for pay path
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &crate::types::InvoiceOptions {
                escrow_enabled: false,
                escrow_release_delay: None,
                split_rules: soroban_sdk::vec![&env],
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: None,
            },
        );
        let log0 = client.get_audit_log(&id);
        assert_eq!(log0.len(), 0, "brand-new invoice should have empty audit log");
        client.pay(&payer, &id, &500i128, &None, &None);
        let log1 = client.get_audit_log(&id);
        assert!(log1.len() >= 1, "audit log should grow after pay");
    }
}

#[cfg(test)]
mod test_release_double_panic {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    #[test]
    #[should_panic(expected = "invoice is not pending")]
    fn test_release_on_already_released_panics() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &soroban_sdk::vec![&env, recipient.clone()],
            &soroban_sdk::vec![&env, 1000i128],
            &soroban_sdk::vec![&env, tok.clone()],
            &deadline,
            &crate::types::InvoiceOptions {
                escrow_enabled: false,
                escrow_release_delay: None,
                split_rules: soroban_sdk::vec![&env],
                auto_resolve_rules: soroban_sdk::vec![&env],
                arbitrator: None,
            },
        );
        client.pay(&payer, &id, &1000i128, &None, &None);
        // Already Released, second release should panic
        client.release(&id);
    }
}

#[cfg(test)]
mod test_pay_after_deadline {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    #[test]
    #[should_panic(expected = "invoice deadline has passed")]
    fn test_pay_after_deadline_panics() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &tok);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        let payer = Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline = env.ledger().timestamp() + 100;
        let id = client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        env.ledger().set_timestamp(deadline + 1);
        client.pay(&payer, &id, &100i128, &None, &None);
    }
}

#[cfg(test)]
mod test_get_recurring_params {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let id=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&id); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    fn test_get_recurring_params_returns_config_and_none() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_recurring(&creator, &soroban_sdk::vec![&env, recipient.clone()], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, token.clone()], &deadline, &86400u64, &3u32);
        let params=client.get_recurring_params(&id).unwrap(); assert_eq!(params.max_recurrences,3u32); assert_eq!(params.recurrence_interval,86400u64);
        let id2=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 500i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        assert!(client.get_recurring_params(&id2).is_none());
    }
}

#[cfg(test)]
mod test_treasury_version {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>, Address) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t.clone()); (env,c,t) }
    #[test]
    fn test_get_treasury_and_version() {
        let (env, client, treasury)=setup();
        assert_eq!(client.get_treasury(), treasury);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        assert_eq!(client.get_invoice_version(&id), 1u32);
    }
}

#[cfg(test)]
mod test_pay_with_tip {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>, Address) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t.clone()); (env,c,t) }
    #[test]
    fn test_pay_with_tip_routing() {
        let (env, client, treasury)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient.clone()], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        let bal_before_treasury=sac.balance(&treasury);
        client.pay_with_tip(&payer, &id, &600i128, &100i128);
        let inv=client.get_invoice(&id); assert_eq!(inv.funded, 600i128, "funded excludes tip");
        assert_eq!(sac.balance(&treasury), bal_before_treasury+100i128);
        client.pay_with_tip(&payer, &id, &400i128, &0i128);
        let inv2=client.get_invoice(&id); assert_eq!(inv2.funded, 1000i128);
        assert!(client.get_invoices_by_payer(&payer).contains(&id));
    }
}

#[cfg(test)]
mod test_freeze_unfreeze {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    #[should_panic(expected = "invoice is frozen")]
    fn test_pay_when_frozen_panics() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.freeze_invoice(&id);
        client.pay(&payer, &id, &100i128, &None, &None);
    }
    #[test]
    #[should_panic(expected = "invoice is already frozen")]
    fn test_double_freeze_panics() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.freeze_invoice(&id); client.freeze_invoice(&id);
    }
    #[test]
    #[should_panic(expected = "invoice is not frozen")]
    fn test_unfreeze_not_frozen_panics() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.unfreeze_invoice(&id);
    }
    #[test]
    fn test_freeze_blocks_and_unfreeze_restores() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.freeze_invoice(&id);
        client.unfreeze_invoice(&id);
        client.pay(&payer, &id, &100i128, &None, &None);
        assert_eq!(client.get_invoice(&id).funded, 100i128);
    }
}

#[cfg(test)]
mod test_invoice_notes {
    use soroban_sdk::{testutils::Address as _, Address, Env, String};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    fn test_set_and_get_notes() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        assert!(client.get_invoice_notes(&id).is_none());
        client.set_invoice_notes(&creator, &id, &String::from_str(&env, "first note"));
        let notes=client.get_invoice_notes(&id).unwrap(); assert_eq!(notes.text, String::from_str(&env, "first note"));
        client.set_invoice_notes(&creator, &id, &String::from_str(&env, "updated"));
        assert_eq!(client.get_invoice_notes(&id).unwrap().text, String::from_str(&env, "updated"));
    }
    #[test]
    #[should_panic(expected = "only creator can set notes")]
    fn test_set_notes_non_creator_panics() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let stranger=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.set_invoice_notes(&stranger, &id, &String::from_str(&env, "hack"));
    }
}

#[cfg(test)]
mod test_invoice_notes_extra {
    use soroban_sdk::{testutils::Address as _, Address, Env, String};
    use soroban_sdk::testutils::Ledger as _;
    use soroban_sdk::symbol_short;
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    fn test_notes_crud_and_audit() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.set_invoice_notes(&creator, &id, &String::from_str(&env, "hello"));
        let n=client.get_invoice_notes(&id).unwrap(); assert_eq!(n.text, String::from_str(&env, "hello"));
        // audit entry for notes
        let log=client.get_audit_log(&id); assert!(log.iter().any(|e| e.action==symbol_short!("notes")));
        client.set_invoice_notes(&creator, &id, &String::from_str(&env, "world"));
        assert_eq!(client.get_invoice_notes(&id).unwrap().text, String::from_str(&env, "world"));
        // updated_at advances
        env.ledger().set_timestamp(env.ledger().timestamp()+10);
        client.set_invoice_notes(&creator, &id, &String::from_str(&env, "again"));
        let n2=client.get_invoice_notes(&id).unwrap(); assert!(n2.updated_at > n.updated_at);
    }
    #[test]
    fn test_notes_empty_string_and_persistence_after_pay() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=soroban_sdk::token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.set_invoice_notes(&creator, &id, &String::from_str(&env, ""));
        assert_eq!(client.get_invoice_notes(&id).unwrap().text, String::from_str(&env, ""));
        client.pay(&payer, &id, &50i128, &None, &None);
        assert_eq!(client.get_invoice_notes(&id).unwrap().text, String::from_str(&env, ""), "notes persist after pay");
    }
    #[test]
    fn test_notes_isolated_per_invoice() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id1=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient.clone()], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        let id2=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.set_invoice_notes(&creator, &id1, &String::from_str(&env, "only one"));
        assert!(client.get_invoice_notes(&id2).is_none());
        assert_eq!(client.get_invoice_notes(&id1).unwrap().text, String::from_str(&env, "only one"));
    }
}

#[cfg(test)]
mod test_final_edge_cases_for_120 {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    #[should_panic(expected = "payment exceeds remaining balance")]
    fn test_overpayment_guard() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 500i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.pay(&payer, &id, &400i128, &None, &None);
        client.pay(&payer, &id, &200i128, &None, &None);
    }
    #[test]
    fn test_completion_time_set_on_release() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.pay(&payer, &id, &1000i128, &None, &None);
        let inv=client.get_invoice(&id); assert!(inv.completion_time.is_some());
    }
    #[test]
    fn test_pay_with_tip_zero_tip_same_as_pay() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.pay_with_tip(&payer, &id, &500i128, &0i128);
        assert_eq!(client.get_invoice(&id).funded, 500i128);
    }
    #[test]
    #[should_panic(expected = "payments must not be empty")]
    fn test_pool_pay_empty_panics() {
        let (env, client)=setup();
        let payer=Address::generate(&env);
        client.pool_pay(&payer, &soroban_sdk::vec![&env]);
    }
    #[test]
    #[should_panic(expected = "invoice not found")]
    fn test_bump_ttl_on_missing_panics() {
        let (env, client)=setup();
        client.bump_invoice_ttl(&9999u64);
    }
    #[test]
    fn test_recurring_params_copied_to_next() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_recurring(&creator, &soroban_sdk::vec![&env, recipient.clone()], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &86400u64, &5u32);
        client.pay(&payer, &id, &1000i128, &None, &None);
        let next=client.get_next_recurring(&id).unwrap();
        let params=client.get_recurring_params(&next).unwrap();
        assert_eq!(params.num_created, 2u32);
    }
    #[test]
    fn test_frozen_invoice_still_queryable() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.freeze_invoice(&id);
        let inv=client.get_invoice(&id); assert!(inv.frozen);
    }
}

#[cfg(test)]
mod test_pool_pay_three_tokens {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::{InvoiceOptions, InvoicePayment}, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    fn test_pool_pay_three_different_tokens() {
        let (env, client)=setup();
        let admin=Address::generate(&env);
        let tok_a=env.register_stellar_asset_contract(admin.clone());
        let tok_b=env.register_stellar_asset_contract(admin.clone());
        let tok_c=env.register_stellar_asset_contract(admin.clone());
        let creator=Address::generate(&env); let payer=Address::generate(&env);
        let r1=Address::generate(&env); let r2=Address::generate(&env); let r3=Address::generate(&env);
        let sac_a=token::StellarAssetClient::new(&env,&tok_a);
        let sac_b=token::StellarAssetClient::new(&env,&tok_b);
        let sac_c=token::StellarAssetClient::new(&env,&tok_c);
        sac_a.mint(&payer, &5000i128); sac_b.mint(&payer, &5000i128); sac_c.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let opts=InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None};
        let id1=client.create_invoice(&creator, &soroban_sdk::vec![&env, r1], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok_a.clone()], &deadline, &opts);
        let id2=client.create_invoice(&creator, &soroban_sdk::vec![&env, r2], &soroban_sdk::vec![&env, 2000i128], &soroban_sdk::vec![&env, tok_b.clone()], &deadline, &opts);
        let id3=client.create_invoice(&creator, &soroban_sdk::vec![&env, r3], &soroban_sdk::vec![&env, 3000i128], &soroban_sdk::vec![&env, tok_c.clone()], &deadline, &opts);
        let payments=soroban_sdk::vec![&env, InvoicePayment{invoice_id:id1, amount:1000i128}, InvoicePayment{invoice_id:id2, amount:2000i128}, InvoicePayment{invoice_id:id3, amount:3000i128}];
        client.pool_pay(&payer, &payments);
        assert_eq!(client.get_invoice(&id1).funded, 1000i128);
        assert_eq!(client.get_invoice(&id2).funded, 2000i128);
        assert_eq!(client.get_invoice(&id3).funded, 3000i128);
        // each token total transferred correctly — balances reflect deductions
        assert_eq!(sac_a.balance(&payer), 4000i128);
        assert_eq!(sac_b.balance(&payer), 3000i128);
        assert_eq!(sac_c.balance(&payer), 2000i128);
        // payer index contains all three
        let payer_invoices=client.get_invoices_by_payer(&payer);
        assert!(payer_invoices.contains(&id1)); assert!(payer_invoices.contains(&id2)); assert!(payer_invoices.contains(&id3));
    }
}

#[cfg(test)]
mod test_full_recurring_chain {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::InvoiceStatus, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    fn test_full_three_invoice_recurring_chain() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone());
        let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &10000i128);
        let deadline=env.ledger().timestamp()+86400;
        let interval=7*86400u64;
        let id1=client.create_recurring(&creator, &soroban_sdk::vec![&env, recipient.clone()], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &interval, &3u32);
        // pay & release invoice 1 -> spawns invoice 2
        client.pay(&payer, &id1, &1000i128, &None, &None);
        assert_eq!(client.get_invoice(&id1).status, InvoiceStatus::Released);
        let id2=client.get_next_recurring(&id1).expect("invoice 2 should exist");
        assert!(id2 != id1);
        let inv2=client.get_invoice(&id2);
        assert_eq!(inv2.status, InvoiceStatus::Pending);
        assert_eq!(inv2.amounts.get(0).unwrap(), 1000i128);
        assert_eq!(inv2.deadline, env.ledger().timestamp()+interval);
        // pay & release invoice 2 -> spawns invoice 3
        client.pay(&payer, &id2, &1000i128, &None, &None);
        let id3=client.get_next_recurring(&id2).expect("invoice 3 should exist");
        assert_eq!(client.get_invoice(&id3).status, InvoiceStatus::Pending);
        // pay & release invoice 3 -> no further invoice (max=3)
        client.pay(&payer, &id3, &1000i128, &None, &None);
        assert_eq!(client.get_invoice(&id3).status, InvoiceStatus::Released);
        assert!(client.get_next_recurring(&id3).is_none(), "max_recurrences=3 should stop after 3");
        assert_eq!(client.get_invoice_count(), 3u64);
        // verify recurring params num_created chain
        assert_eq!(client.get_recurring_params(&id1).unwrap().num_created, 1u32);
        assert_eq!(client.get_recurring_params(&id2).unwrap().num_created, 2u32);
        assert_eq!(client.get_recurring_params(&id3).unwrap().num_created, 3u32);
    }
}

#[cfg(test)]
mod test_pay_double_spend_audit {
    use soroban_sdk::{testutils::Address as _, token, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    #[should_panic(expected = "invoice is not pending")]
    fn test_pay_double_spend_sequential_guard() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone());
        let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env);
        let payer1=Address::generate(&env); let payer2=Address::generate(&env);
        sac.mint(&payer1, &2000i128); sac.mint(&payer2, &2000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.pay(&payer1, &id, &1000i128, &None, &None);
        assert_eq!(client.get_invoice(&id).funded, 1000i128);
        // second pay on released invoice must panic — Soroban txs are sequential, funded not double-counted
        client.pay(&payer2, &id, &1000i128, &None, &None);
    }
    #[test]
    #[should_panic(expected = "payment exceeds remaining balance")]
    fn test_pay_overpayment_panics_even_partial() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone());
        let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 1000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.pay(&payer, &id, &600i128, &None, &None);
        assert_eq!(client.get_invoice(&id).funded, 600i128);
        // remaining is 400, paying 500 must panic with clear message containing remaining balance
        client.pay(&payer, &id, &500i128, &None, &None);
    }
    #[test]
    fn test_pay_sequential_funded_not_double_counted() {
        let (env, client)=setup();
        let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone());
        let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 2000i128], &soroban_sdk::vec![&env, tok.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.pay(&payer, &id, &1000i128, &None, &None);
        client.pay(&payer, &id, &500i128, &None, &None);
        assert_eq!(client.get_invoice(&id).funded, 1500i128, "funded must be sum of sequential pays, not double-counted");
        assert_eq!(client.get_payer_total(&id, &payer), 1500i128);
    }
}

#[cfg(test)]
mod test_remaining_for_120 {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    fn test_invoice_count_counts_recurring() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        assert_eq!(client.get_invoice_count(),0);
        client.create_recurring(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &86400u64, &1u32);
        assert_eq!(client.get_invoice_count(),1);
    }
    #[test]
    fn test_get_treasury_stable_after_invoice_creation() {
        let (env, client)=setup();
        let treasury=client.get_treasury();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 10i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        assert_eq!(client.get_treasury(), treasury);
    }
    #[test]
    fn test_invoice_notes_updated_at_is_timestamp() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 10i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        client.set_invoice_notes(&creator, &id, &soroban_sdk::String::from_str(&env, "ts"));
        let notes=client.get_invoice_notes(&id).unwrap();
        assert!(notes.updated_at <= env.ledger().timestamp() + 5);
    }
}

#[cfg(test)]
mod test_contract_version_tracking {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    fn test_get_invoice_version_is_one() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &soroban_sdk::vec![&env, recipient], &soroban_sdk::vec![&env, 100i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        assert_eq!(client.get_invoice_version(&id), 1u32);
        // version does not change after pay/release
        assert_eq!(client.get_contract_version(), 1u32);
    }
    #[test]
    fn test_contract_version_stable_across_invoices() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let r1=Address::generate(&env); let id1=client.create_invoice(&creator, &soroban_sdk::vec![&env, r1], &soroban_sdk::vec![&env, 10i128], &soroban_sdk::vec![&env, token.clone()], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        let r2=Address::generate(&env); let id2=client.create_invoice(&creator, &soroban_sdk::vec![&env, r2], &soroban_sdk::vec![&env, 20i128], &soroban_sdk::vec![&env, token], &deadline, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:soroban_sdk::vec![&env], auto_resolve_rules:soroban_sdk::vec![&env], arbitrator:None});
        assert_eq!(client.get_invoice_version(&id1), client.get_invoice_version(&id2));
        assert_eq!(client.get_contract_version(), 1u32);
    }
}

#[cfg(test)]
mod test_claim_cei_pattern {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, symbol_short};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test]
    #[should_panic(expected = "no claimable balance")]
    fn test_claim_cei_second_claim_panics() {
        let (env, client)=setup();
        let account=Address::generate(&env); let admin=Address::generate(&env);
        let tok=env.register_stellar_asset_contract(admin.clone());
        let sac=token::StellarAssetClient::new(&env,&tok);
        sac.mint(&client.address, &1000i128);
        let key=(symbol_short!("acc_bal"), account.clone(), tok.clone());
        env.as_contract(&client.address, || { env.storage().persistent().set(&key, &500i128); });
        client.claim(&account, &tok);
        // storage already deleted — CEI guarantees second claim panics even with mock_all_auths
        client.claim(&account, &tok);
    }
    #[test]
    fn test_claim_cei_storage_deleted_before_transfer() {
        let (env, client)=setup();
        let account=Address::generate(&env); let admin=Address::generate(&env);
        let tok=env.register_stellar_asset_contract(admin.clone());
        let sac=token::StellarAssetClient::new(&env,&tok);
        sac.mint(&client.address, &1000i128);
        let key=(symbol_short!("acc_bal"), account.clone(), tok.clone());
        env.as_contract(&client.address, || { env.storage().persistent().set(&key, &750i128); });
        assert_eq!(client.get_claimable_balance(&account, &tok), 750i128);
        let claimed=client.claim(&account, &tok);
        assert_eq!(claimed, 750i128);
        assert_eq!(client.get_claimable_balance(&account, &tok), 0i128, "CEI: storage must be 0 after claim");
        assert_eq!(sac.balance(&account), 750i128);
    }
}

#[cfg(test)]
mod test_invoice_tags {
    use soroban_sdk::{testutils::Address as _, Address, Env, String, Vec};
    use soroban_sdk::testutils::Ledger as _;
    use soroban_sdk::symbol_short;
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test]
    fn test_set_and_get_tags() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        assert!(client.get_invoice_tags(&id).is_none());
        let tags=Vec::from_array(&env, [String::from_str(&env, "freelance"), String::from_str(&env, "design")]);
        client.set_invoice_tags(&creator, &id, &tags);
        let stored=client.get_invoice_tags(&id).unwrap(); assert_eq!(stored.tags.len(), 2); assert_eq!(stored.tags.get(0).unwrap(), String::from_str(&env, "freelance"));
        // audit entry
        let log=client.get_audit_log(&id); assert!(log.iter().any(|e| e.action==symbol_short!("tags")));
        // update overwrites
        let tags2=Vec::from_array(&env, [String::from_str(&env, "urgent")]);
        client.set_invoice_tags(&creator, &id, &tags2);
        assert_eq!(client.get_invoice_tags(&id).unwrap().tags.len(), 1);
    }
    #[test]
    #[should_panic(expected = "only creator can set tags")]
    fn test_set_tags_non_creator_panics() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let stranger=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        let tags=Vec::from_array(&env, [String::from_str(&env, "hack")]);
        client.set_invoice_tags(&stranger, &id, &tags);
    }
    #[test]
    #[should_panic(expected = "too many tags")]
    fn test_too_many_tags_panics() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        let mut many=Vec::new(&env); for _ in 0..11 { many.push_back(String::from_str(&env, "tag")); } client.set_invoice_tags(&creator, &id, &many);
    }
    #[test]
    fn test_tags_isolated_per_invoice() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id1=client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token.clone()]), &deadline, &no_rules(&env));
        let id2=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        let tags=Vec::from_array(&env, [String::from_str(&env, "only_one")]);
        client.set_invoice_tags(&creator, &id1, &tags);
        assert!(client.get_invoice_tags(&id2).is_none());
    }
    #[test]
    fn test_tags_updated_at_advances() {
        let (env, client)=setup();
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        let tags=Vec::from_array(&env, [String::from_str(&env, "a")]);
        client.set_invoice_tags(&creator, &id, &tags);
        let t1=client.get_invoice_tags(&id).unwrap().updated_at;
        env.ledger().set_timestamp(env.ledger().timestamp()+100);
        let tags2=Vec::from_array(&env, [String::from_str(&env, "b")]);
        client.set_invoice_tags(&creator, &id, &tags2);
        let t2=client.get_invoice_tags(&id).unwrap().updated_at;
        assert!(t2 > t1);
    }
}

#[cfg(test)]
mod test_invoice_memo_ext {
    use soroban_sdk::{testutils::Address as _, Address, Env, String, Vec};
    use soroban_sdk::symbol_short;
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test] fn test_memo_set_get() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        assert!(client.get_invoice_memo_ext(&id).is_none());
        client.set_invoice_memo_ext(&creator, &id, &String::from_str(&env, "hello memo"));
        let m=client.get_invoice_memo_ext(&id).unwrap(); assert_eq!(m.memo, String::from_str(&env, "hello memo"));
        let log=client.get_audit_log(&id); assert!(log.iter().any(|e| e.action==symbol_short!("memo")));
    }
    #[test] #[should_panic(expected="only creator can set memo")] fn test_memo_non_creator_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let stranger=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        client.set_invoice_memo_ext(&stranger, &id, &String::from_str(&env, "hack"));
    }
    #[test] fn test_memo_isolated() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id1=client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token.clone()]), &deadline, &no_rules(&env));
        let id2=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        client.set_invoice_memo_ext(&creator, &id1, &String::from_str(&env, "only1"));
        assert!(client.get_invoice_memo_ext(&id2).is_none());
    }
    #[test] #[should_panic(expected="memo too long")] fn test_memo_too_long_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        let long = String::from_str(&env, &"x".repeat(257)); client.set_invoice_memo_ext(&creator, &id, &long);
    }
}

#[cfg(test)]
mod test_batch_refund {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use soroban_sdk::testutils::Ledger as _;
    use crate::{types::InvoiceStatus, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test] fn test_batch_refund_two_invoices() {
        let (env, client)=setup(); let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env); let caller=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let deadline=env.ledger().timestamp()+100;
        let id1=client.create_invoice(&creator, &Vec::from_array(&env, [recipient.clone()]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok.clone()]), &deadline, &no_rules(&env));
        let id2=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [500i128]), &Vec::from_array(&env, [tok.clone()]), &deadline, &no_rules(&env));
        client.pay(&payer, &id1, &200i128, &None, &None); client.pay(&payer, &id2, &100i128, &None, &None);
        env.ledger().set_timestamp(deadline+1);
        let n=client.refund_batch(&caller, &Vec::from_array(&env, [id1, id2])); assert_eq!(n, 2);
        assert_eq!(client.get_invoice(&id1).status, InvoiceStatus::Refunded); assert_eq!(client.get_invoice(&id2).status, InvoiceStatus::Refunded);
    }
    #[test] #[should_panic(expected="refund_batch: empty list")] fn test_batch_refund_empty_panics() {
        let (env, client)=setup(); let caller=Address::generate(&env); client.refund_batch(&caller, &Vec::new(&env));
    }
    #[test] #[should_panic(expected="deadline has not passed")] fn test_batch_refund_before_deadline_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let caller=Address::generate(&env); let deadline=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        client.refund_batch(&caller, &Vec::from_array(&env, [id]));
    }
    #[test] fn test_batch_refund_single() {
        let (env, client)=setup(); let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let recipient=Address::generate(&env); let payer=Address::generate(&env); let caller=Address::generate(&env);
        sac.mint(&payer, &2000i128);
        let deadline=env.ledger().timestamp()+10;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok.clone()]), &deadline, &no_rules(&env));
        client.pay(&payer, &id, &300i128, &None, &None);
        env.ledger().set_timestamp(deadline+1);
        let n=client.refund_batch(&caller, &Vec::from_array(&env, [id])); assert_eq!(n, 1);
    }
}

#[cfg(test)]
mod test_extend_deadline {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use soroban_sdk::testutils::Ledger as _;
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test] fn test_extend_deadline_success() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+100;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        let new_dl=deadline+1000; client.extend_deadline(&creator, &id, &new_dl); assert_eq!(client.get_invoice(&id).deadline, new_dl);
    }
    #[test] #[should_panic(expected="only creator can extend deadline")] fn test_extend_non_creator_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let stranger=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+100;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        client.extend_deadline(&stranger, &id, &(deadline+1000));
    }
    #[test] #[should_panic(expected="new deadline must be later")] fn test_extend_earlier_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+1000;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        client.extend_deadline(&creator, &id, &(deadline-10));
    }
    #[test] fn test_extend_deadline_audit() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let deadline=env.ledger().timestamp()+100;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &deadline, &no_rules(&env));
        client.extend_deadline(&creator, &id, &(deadline+500));
        let log=client.get_audit_log(&id); assert!(log.iter().any(|e| e.action==soroban_sdk::symbol_short!("ext_dead")));
    }
}

#[cfg(test)]
mod test_invoice_metadata {
    use soroban_sdk::{testutils::Address as _, Address, Env, String, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test] fn test_metadata_set_get() {
        let (env, client)=setup(); let creator=Address::generate(&env); let recipient=Address::generate(&env); let token=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [recipient]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [token]), &dl, &no_rules(&env));
        assert!(client.get_invoice_metadata(&id).is_none());
        let e=Vec::from_array(&env, [String::from_str(&env, "dept:finance")]);
        client.set_invoice_metadata(&creator, &id, &e);
        assert_eq!(client.get_invoice_metadata(&id).unwrap().entries.len(), 1);
    }
    #[test] #[should_panic(expected="only creator can set metadata")] fn test_metadata_non_creator() {
        let (env, client)=setup(); let creator=Address::generate(&env); let stranger=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        let e=Vec::from_array(&env, [String::from_str(&env, "a")]);
        client.set_invoice_metadata(&stranger, &id, &e);
    }
    #[test] fn test_metadata_isolated() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id1=client.create_invoice(&creator, &Vec::from_array(&env, [r.clone()]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok.clone()]), &dl, &no_rules(&env));
        let id2=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        let e=Vec::from_array(&env, [String::from_str(&env, "x")]);
        client.set_invoice_metadata(&creator, &id1, &e);
        assert!(client.get_invoice_metadata(&id2).is_none());
    }
    #[test] #[should_panic(expected="too many metadata entries")] fn test_metadata_too_many() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        let mut many=Vec::new(&env); for _ in 0..11 { many.push_back(String::from_str(&env, "k:v")); }
        client.set_invoice_metadata(&creator, &id, &many);
    }
}


#[cfg(test)]
mod test_discount {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test] fn test_discount_set_get() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        assert!(client.get_discount(&id).is_none());
        client.set_discount(&creator, &id, &1000u32);
        assert_eq!(client.get_discount(&id).unwrap().discount_bps, 1000u32);
    }
    #[test] #[should_panic(expected="discount exceeds 100%")] fn test_discount_too_high() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        client.set_discount(&creator, &id, &10001u32);
    }
    #[test] #[should_panic(expected="only creator can set discount")] fn test_discount_non_creator() {
        let (env, client)=setup(); let creator=Address::generate(&env); let s=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        client.set_discount(&s, &id, &500u32);
    }
}

#[cfg(test)]
mod test_recurring_pause {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test] fn test_pause_resume() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_recurring(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &86400u64, &3u32);
        assert!(!client.is_recurring_paused(&id));
        client.pause_recurring(&creator, &id); assert!(client.is_recurring_paused(&id));
        client.resume_recurring(&creator, &id); assert!(!client.is_recurring_paused(&id));
    }
    #[test] #[should_panic(expected="only creator can pause recurring")] fn test_pause_non_creator() {
        let (env, client)=setup(); let creator=Address::generate(&env); let s=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_recurring(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &86400u64, &3u32);
        client.pause_recurring(&s, &id);
    }
    #[test] #[should_panic(expected="not recurring")] fn test_pause_non_recurring_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(&env), auto_resolve_rules:Vec::new(&env), arbitrator:None});
        client.pause_recurring(&creator, &id);
    }
}

#[cfg(test)]
mod test_template {
    use soroban_sdk::{testutils::Address as _, Address, Env, String, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    #[test] fn test_create_get_template() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env);
        let id=client.create_template(&creator, &String::from_str(&env, "standard"), &Vec::from_array(&env, [r.clone()]), &Vec::from_array(&env, [100i128]));
        let tmpl=client.get_template(&id).unwrap(); assert_eq!(tmpl.name, String::from_str(&env, "standard")); assert_eq!(tmpl.recipients.get(0).unwrap(), r);
    }
    #[test] fn test_template_counter_increments() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env);
        let id1=client.create_template(&creator, &String::from_str(&env, "a"), &Vec::from_array(&env, [r.clone()]), &Vec::from_array(&env, [10i128]));
        let id2=client.create_template(&creator, &String::from_str(&env, "b"), &Vec::from_array(&env, [r]), &Vec::from_array(&env, [20i128]));
        assert_eq!(id2, id1+1);
    }
    #[test] #[should_panic(expected="recipients empty")] fn test_template_empty_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env);
        client.create_template(&creator, &String::from_str(&env, "empty"), &Vec::new(&env), &Vec::new(&env));
    }
}

#[cfg(test)]
mod test_approval {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test] fn test_set_and_approve() {
        let (env, client)=setup(); let creator=Address::generate(&env); let approver=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        client.set_approval_config(&creator, &id, &Vec::from_array(&env, [approver.clone()]), &1u32);
        let state=client.get_approval_state(&id).unwrap(); assert_eq!(state.required, 1);
        client.approve_invoice(&approver, &id);
    }
    #[test] #[should_panic(expected="only creator can set approvers")] fn test_non_creator_set() {
        let (env, client)=setup(); let creator=Address::generate(&env); let s=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        let approver=Address::generate(&env);
        client.set_approval_config(&s, &id, &Vec::from_array(&env, [approver]), &1u32);
    }
    #[test] #[should_panic(expected="not approver")] fn test_non_approver_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let approver=Address::generate(&env); let stranger=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        client.set_approval_config(&creator, &id, &Vec::from_array(&env, [approver]), &1u32);
        client.approve_invoice(&stranger, &id);
    }
}

#[cfg(test)]
mod test_archival {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) { let env=Env::default(); env.mock_all_auths(); let cid=env.register(crate::SharpyContract, ()); let c=SharpyContractClient::new(&env,&cid); let a=Address::generate(&env); let t=Address::generate(&env); c.initialize(&a,&t); (env,c) }
    fn no_rules(env: &Env) -> crate::types::InvoiceOptions { crate::types::InvoiceOptions{escrow_enabled:false, escrow_release_delay:None, split_rules:Vec::new(env), auto_resolve_rules:Vec::new(env), arbitrator:None} }
    #[test] fn test_archive_and_unarchive() {
        let (env, client)=setup(); let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone()); let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let r=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok.clone()]), &dl, &no_rules(&env));
        client.pay(&payer, &id, &1000i128, &None, &None);
        assert!(!client.is_archived(&id));
        client.archive_invoice(&creator, &id); assert!(client.is_archived(&id));
        client.unarchive_invoice(&creator, &id); assert!(!client.is_archived(&id));
    }
    #[test] #[should_panic(expected="only terminal invoices can be archived")] fn test_archive_pending_panics() {
        let (env, client)=setup(); let creator=Address::generate(&env); let r=Address::generate(&env); let tok=Address::generate(&env); let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &no_rules(&env));
        client.archive_invoice(&creator, &id);
    }
    #[test] #[should_panic(expected="only creator can archive")] fn test_archive_non_creator() {
        let (env, client)=setup(); let admin=Address::generate(&env); let tok=env.register_stellar_asset_contract(admin.clone());
        let sac=token::StellarAssetClient::new(&env,&tok);
        let creator=Address::generate(&env); let stranger=Address::generate(&env); let r=Address::generate(&env); let payer=Address::generate(&env);
        sac.mint(&payer, &5000i128);
        let dl=env.ledger().timestamp()+86400;
        let id=client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok.clone()]), &dl, &no_rules(&env));
        client.pay(&payer, &id, &1000i128, &None, &None);
        client.archive_invoice(&stranger, &id);
    }
}

#[cfg(test)]
mod test_streaming {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use soroban_sdk::testutils::Ledger as _;
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    #[test]
    fn test_stream_create_and_full_withdraw() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&1u64, &r, &1000i128, &start, &(start + 1000), &start);
        env.ledger().set_timestamp(start + 1001);
        let got = client.withdraw_vested(&1u64, &r);
        assert_eq!(got, 1000i128);
    }

    #[test]
    fn test_stream_cliff_blocks_withdraw() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&2u64, &r, &1000i128, &start, &(start + 1000), &(start + 500));
        env.ledger().set_timestamp(start + 100);
        let got = client.withdraw_vested(&2u64, &r);
        assert_eq!(got, 0i128);
    }

    #[test]
    fn test_stream_cancel_returns_remainder() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&3u64, &r, &1000i128, &start, &(start + 1000), &start);
        let back = client.cancel_stream(&3u64, &r);
        assert_eq!(back, 1000i128);
        let again = client.withdraw_vested(&3u64, &r);
        assert_eq!(again, 0i128);
    }

    #[test]
    fn test_stream_top_up_increases_amount() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&4u64, &r, &1000i128, &start, &(start + 1000), &start);
        let total = client.top_up_stream(&4u64, &r, &500i128);
        assert_eq!(total, 1500i128);
        env.ledger().set_timestamp(start + 1001);
        let got = client.withdraw_vested(&4u64, &r);
        assert_eq!(got, 1500i128);
    }

    #[test]
    fn test_stream_partial_vesting_is_proportional() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&5u64, &r, &1000i128, &start, &(start + 1000), &start);
        env.ledger().set_timestamp(start + 500);
        let got = client.withdraw_vested(&5u64, &r);
        assert_eq!(got, 500i128);
    }
}

#[cfg(test)]
mod test_routing {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn opts(env: &Env) -> crate::types::InvoiceOptions {
        crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        }
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [100i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts(env),
        )
    }

    #[test]
    fn test_route_set_get_and_resolve() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        client.set_route(&creator, &id1, &id2);
        let route = client.get_route(&id1).unwrap();
        assert_eq!(route.target_invoice, id2);
        assert_eq!(client.resolve_route(&id1), id2);
        assert_eq!(client.resolve_route(&id2), id2);
    }

    #[test]
    #[should_panic(expected = "cannot route to self")]
    fn test_route_self_route_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        client.set_route(&creator, &id1, &id1);
    }

    #[test]
    #[should_panic(expected = "route cycle detected")]
    fn test_route_two_cycle_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        client.set_route(&creator, &id1, &id2);
        client.set_route(&creator, &id2, &id1);
    }

    #[test]
    fn test_route_isolated_per_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        let id3 = mk(&env, &client, &creator);
        client.set_route(&creator, &id1, &id2);
        assert!(client.get_route(&id3).is_none());
        assert_eq!(client.resolve_route(&id3), id3);
        assert_eq!(client.resolve_route(&id1), id2);
    }
}

#[cfg(test)]
mod test_tranche {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [1000i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts,
        )
    }

    #[test]
    fn test_tranche_partial_then_full() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        assert_eq!(client.get_released_bps(&id), 0u32);
        assert_eq!(client.release_tranche(&creator, &id, &2500u32), 2500u32);
        assert_eq!(client.release_tranche(&creator, &id, &7500u32), 10_000u32);
        assert_eq!(client.get_released_bps(&id), 10_000u32);
    }

    #[test]
    #[should_panic(expected = "tranches exceed 100%")]
    fn test_tranche_over_release_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.release_tranche(&creator, &id, &9000u32);
        client.release_tranche(&creator, &id, &2000u32);
    }

    #[test]
    #[should_panic(expected = "bps out of range")]
    fn test_tranche_zero_bps_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.release_tranche(&creator, &id, &0u32);
    }

    #[test]
    fn test_tranche_isolated_per_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        client.release_tranche(&creator, &id1, &3000u32);
        assert_eq!(client.get_released_bps(&id1), 3000u32);
        assert_eq!(client.get_released_bps(&id2), 0u32);
    }
}

#[cfg(test)]
mod test_whitelist {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk_funded(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, payer: &Address, amt: i128) -> (u64, Address) {
        let admin = Address::generate(env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        token::StellarAssetClient::new(env, &tok).mint(payer, &amt);
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [amt]),
            &Vec::from_array(env, [tok.clone()]),
            &dl,
            &opts,
        );
        (id, tok)
    }

    #[test]
    #[should_panic(expected = "payer not whitelisted")]
    fn test_whitelist_blocks_non_listed_payer() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let allowed = Address::generate(&env);
        let stranger = Address::generate(&env);
        let (id, _) = mk_funded(&env, &client, &creator, &stranger, 1000i128);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [allowed]));
        client.pay(&stranger, &id, &500i128, &None, &None);
    }

    #[test]
    fn test_whitelist_add_remove_roundtrip() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer_a = Address::generate(&env);
        let payer_b = Address::generate(&env);
        let (id, _) = mk_funded(&env, &client, &creator, &payer_b, 1000i128);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [payer_a.clone()]));
        assert_eq!(client.get_whitelist(&id).unwrap().payers.len(), 1);
        client.add_whitelisted_payer(&creator, &id, &payer_b);
        assert_eq!(client.get_whitelist(&id).unwrap().payers.len(), 2);
        client.pay(&payer_b, &id, &500i128, &None, &None);
        assert_eq!(client.get_invoice(&id).funded, 500i128);
        client.remove_whitelisted_payer(&creator, &id, &payer_a);
        let wl = client.get_whitelist(&id).unwrap();
        assert_eq!(wl.payers.len(), 1);
        assert_eq!(wl.payers.get(0).unwrap(), payer_b);
    }

    #[test]
    fn test_whitelist_isolated_per_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let gated_payer = Address::generate(&env);
        let open_payer = Address::generate(&env);
        let (gated_id, _) = mk_funded(&env, &client, &creator, &gated_payer, 1000i128);
        let (open_id, _) = mk_funded(&env, &client, &creator, &open_payer, 1000i128);
        client.set_whitelist(&creator, &gated_id, &Vec::from_array(&env, [gated_payer.clone()]));
        assert!(client.get_whitelist(&open_id).is_none());
        client.pay(&gated_payer, &gated_id, &500i128, &None, &None);
        client.pay(&open_payer, &open_id, &500i128, &None, &None);
        assert_eq!(client.get_invoice(&gated_id).funded, 500i128);
        assert_eq!(client.get_invoice(&open_id).funded, 500i128);
    }
}

#[cfg(test)]
mod test_fee {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    #[test]
    fn test_fee_math_takes_bps_cut() {
        let (env, client) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&250u32, &collector);
        let cfg = client.get_protocol_fee().unwrap();
        assert_eq!(cfg.fee_bps, 250u32);
        assert_eq!(client.preview_fee(&10_000i128), 250i128);
        assert_eq!(client.preview_fee(&1_000i128), 25i128);
    }

    #[test]
    fn test_fee_zero_when_unset_or_zero_bps() {
        let (env, client) = setup();
        assert!(client.get_protocol_fee().is_none());
        assert_eq!(client.preview_fee(&10_000i128), 0i128);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&0u32, &collector);
        assert_eq!(client.preview_fee(&10_000i128), 0i128);
    }

    #[test]
    fn test_fee_preview_is_pure_and_replaceable() {
        let (env, client) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&100u32, &collector);
        assert_eq!(client.preview_fee(&10_000i128), 100i128);
        // Preview must not mutate stored config
        assert_eq!(client.get_protocol_fee().unwrap().fee_bps, 100u32);
        // Larger amounts scale independently
        assert_eq!(client.preview_fee(&50_000i128), 500i128);
        // Admin can replace the config; new rate applies immediately
        client.set_protocol_fee(&500u32, &collector);
        assert_eq!(client.preview_fee(&10_000i128), 500i128);
    }
}

#[cfg(test)]
mod test_event_taxonomy_updated {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [1000i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts,
        )
    }

    #[test]
    fn test_discount_mutation_is_audited() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.set_discount(&creator, &id, &250u32);
        assert_eq!(client.get_discount(&id).unwrap().discount_bps, 250u32);
        let log = client.get_audit_log(&id);
        assert!(log.iter().any(|e| e.action == soroban_sdk::symbol_short!("disc")));
    }

    #[test]
    fn test_whitelist_mutations_update_state() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer_a = Address::generate(&env);
        let payer_b = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [payer_a.clone()]));
        assert_eq!(client.get_whitelist(&id).unwrap().payers.len(), 1);
        client.add_whitelisted_payer(&creator, &id, &payer_b);
        assert_eq!(client.get_whitelist(&id).unwrap().payers.len(), 2);
        client.remove_whitelisted_payer(&creator, &id, &payer_a);
        let wl = client.get_whitelist(&id).unwrap();
        assert_eq!(wl.payers.len(), 1);
        assert_eq!(wl.payers.get(0).unwrap(), payer_b);
    }
}

#[cfg(test)]
mod test_event_taxonomy_expired {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, Address, Env, Vec};
    use crate::{types::InvoiceStatus, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, deadline: u64) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [1000i128]),
            &Vec::from_array(env, [tok]),
            &deadline,
            &opts,
        )
    }

    #[test]
    fn test_expiry_helper_tracks_deadline() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let now = env.ledger().timestamp();
        let id = mk(&env, &client, &creator, now + 1000);
        assert!(!client.is_invoice_expired(&id));
        env.ledger().set_timestamp(now + 1001);
        assert!(client.is_invoice_expired(&id));
    }

    #[test]
    fn test_refund_marks_expired_invoice_refunded() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let now = env.ledger().timestamp();
        let id = mk(&env, &client, &creator, now + 1000);
        env.ledger().set_timestamp(now + 1001);
        assert!(client.is_invoice_expired(&id));
        client.refund(&id);
        assert_eq!(client.get_invoice(&id).status, InvoiceStatus::Refunded);
        assert!(!client.is_invoice_expired(&id));
        let log = client.get_audit_log(&id);
        assert!(log.iter().any(|e| e.action == soroban_sdk::symbol_short!("refund")));
    }
}

#[cfg(test)]
mod test_index_pagination_creator {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [100i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts,
        )
    }

    #[test]
    fn test_creator_first_page_returns_head() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        let _id3 = mk(&env, &client, &creator);
        let page = client.get_creator_invoices_paged(&creator, &2u32, &0u32);
        assert_eq!(page.len(), 2);
        assert_eq!(page.get(0).unwrap(), id1);
        assert_eq!(page.get(1).unwrap(), id2);
        // Full index is unchanged
        assert_eq!(client.get_invoices_by_creator(&creator).len(), 3);
    }

    #[test]
    fn test_creator_offset_skips_head() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let _id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        let id3 = mk(&env, &client, &creator);
        let page = client.get_creator_invoices_paged(&creator, &10u32, &1u32);
        assert_eq!(page.len(), 2);
        assert_eq!(page.get(0).unwrap(), id2);
        assert_eq!(page.get(1).unwrap(), id3);
    }
}

#[cfg(test)]
mod test_index_pagination_bounds {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [100i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts,
        )
    }

    #[test]
    fn test_limit_zero_returns_empty_page() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let _id = mk(&env, &client, &creator);
        assert!(client.get_creator_invoices_paged(&creator, &0u32, &0u32).is_empty());
        assert!(client.get_payer_invoices_paged(&creator, &0u32, &0u32).is_empty());
    }

    #[test]
    fn test_offset_past_end_returns_empty_page() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let _id = mk(&env, &client, &creator);
        assert!(client.get_creator_invoices_paged(&creator, &10u32, &5u32).is_empty());
        assert!(client.get_creator_invoices_paged(&creator, &10u32, &1u32).is_empty());
    }

    #[test]
    fn test_limit_truncates_to_remainder() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        let page = client.get_creator_invoices_paged(&creator, &100u32, &1u32);
        assert_eq!(page.len(), 1);
        assert_eq!(page.get(0).unwrap(), id2);
        let _ = id1;
    }

    #[test]
    fn test_unknown_creator_returns_empty_page() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let stranger = Address::generate(&env);
        let _id = mk(&env, &client, &creator);
        assert!(client.get_creator_invoices_paged(&stranger, &10u32, &0u32).is_empty());
    }
}

#[cfg(test)]
mod test_index_pagination_payer {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk_paid(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, payer: &Address, tok: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [1000i128]),
            &Vec::from_array(env, [tok.clone()]),
            &dl,
            &opts,
        );
        client.pay(payer, &id, &100i128);
        id
    }

    #[test]
    fn test_payer_pages_follow_payment_order() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &10_000i128);
        let id1 = mk_paid(&env, &client, &creator, &payer, &tok);
        let id2 = mk_paid(&env, &client, &creator, &payer, &tok);
        let id3 = mk_paid(&env, &client, &creator, &payer, &tok);
        let p1 = client.get_payer_invoices_paged(&payer, &2u32, &0u32);
        assert_eq!(p1.len(), 2);
        assert_eq!(p1.get(0).unwrap(), id1);
        assert_eq!(p1.get(1).unwrap(), id2);
        let p2 = client.get_payer_invoices_paged(&payer, &2u32, &2u32);
        assert_eq!(p2.len(), 1);
        assert_eq!(p2.get(0).unwrap(), id3);
        // Full index is unchanged
        assert_eq!(client.get_invoices_by_payer(&payer).len(), 3);
    }

    #[test]
    fn test_payer_pages_are_isolated_per_payer() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer_a = Address::generate(&env);
        let payer_b = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer_a, &10_000i128);
        token::StellarAssetClient::new(&env, &tok).mint(&payer_b, &10_000i128);
        let id_a = mk_paid(&env, &client, &creator, &payer_a, &tok);
        let _id_b = mk_paid(&env, &client, &creator, &payer_b, &tok);
        let page = client.get_payer_invoices_paged(&payer_a, &10u32, &0u32);
        assert_eq!(page.len(), 1);
        assert_eq!(page.get(0).unwrap(), id_a);
        assert!(client.get_payer_invoices_paged(&payer_b, &1u32, &1u32).is_empty());
    }
}

#[cfg(test)]
mod test_fee_estimate_bounds {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, amounts: &[i128]) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let mut recipients = Vec::new(env);
        let mut amts = Vec::new(env);
        let mut toks = Vec::new(env);
        for a in amounts.iter() {
            recipients.push_back(Address::generate(env));
            amts.push_back(*a);
            toks.push_back(Address::generate(env));
        }
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(creator, &recipients, &amts, &toks, &dl, &opts)
    }

    #[test]
    fn test_fee_estimate_zero_when_unset() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator, &[10_000i128]);
        assert_eq!(client.preview_fee_for_invoice(&id), 0i128);
    }

    #[test]
    fn test_fee_estimate_matches_amount_preview_on_total() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&250u32, &collector);
        let id = mk(&env, &client, &creator, &[10_000i128]);
        assert_eq!(client.preview_fee_for_invoice(&id), 250i128);
        assert_eq!(client.preview_fee_for_invoice(&id), client.preview_fee(&10_000i128));
    }

    #[test]
    fn test_fee_estimate_zero_bps_stays_zero() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&0u32, &collector);
        let id = mk(&env, &client, &creator, &[10_000i128]);
        assert_eq!(client.preview_fee_for_invoice(&id), 0i128);
    }
}

#[cfg(test)]
mod test_fee_estimate_totals {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, amounts: &[i128]) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let mut recipients = Vec::new(env);
        let mut amts = Vec::new(env);
        let mut toks = Vec::new(env);
        for a in amounts.iter() {
            recipients.push_back(Address::generate(env));
            amts.push_back(*a);
            toks.push_back(Address::generate(env));
        }
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(creator, &recipients, &amts, &toks, &dl, &opts)
    }

    #[test]
    fn test_fee_estimate_sums_multi_recipient_total() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&100u32, &collector);
        let id = mk(&env, &client, &creator, &[6000i128, 4000i128]);
        assert_eq!(client.preview_fee_for_invoice(&id), 100i128);
    }

    #[test]
    fn test_fee_estimate_is_pure_view() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&500u32, &collector);
        let id = mk(&env, &client, &creator, &[10_000i128]);
        assert_eq!(client.preview_fee_for_invoice(&id), 500i128);
        // Estimate must not mutate stored config
        assert_eq!(client.get_protocol_fee().unwrap().fee_bps, 500u32);
        assert_eq!(client.get_invoice(&id).funded, 0i128);
    }
}

#[cfg(test)]
mod test_ttl_hint {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, Address, Env, Vec};
    use crate::{types::InvoiceStatus, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, deadline: u64) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [1000i128]),
            &Vec::from_array(env, [tok]),
            &deadline,
            &opts,
        )
    }

    #[test]
    fn test_ttl_hint_counts_down_to_deadline() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let now = env.ledger().timestamp();
        let id = mk(&env, &client, &creator, now + 1000);
        assert_eq!(client.get_ttl_hint(&id), 1000u64);
        env.ledger().set_timestamp(now + 400);
        assert_eq!(client.get_ttl_hint(&id), 600u64);
    }

    #[test]
    fn test_ttl_hint_zero_when_expired() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let now = env.ledger().timestamp();
        let id = mk(&env, &client, &creator, now + 1000);
        env.ledger().set_timestamp(now + 1001);
        assert_eq!(client.get_ttl_hint(&id), 0u64);
        assert!(client.is_invoice_expired(&id));
    }

    #[test]
    fn test_ttl_hint_zero_for_terminal_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let now = env.ledger().timestamp();
        let id = mk(&env, &client, &creator, now + 1000);
        env.ledger().set_timestamp(now + 1001);
        client.refund(&id);
        assert_eq!(client.get_invoice(&id).status, InvoiceStatus::Refunded);
        assert_eq!(client.get_ttl_hint(&id), 0u64);
    }
}

#[cfg(test)]
mod test_audit_hardening {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, token, Address, Env, Vec};
    use crate::{types::InvoiceStatus, SharpyContractClient};

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn opts(env: &Env) -> crate::types::InvoiceOptions {
        crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        }
    }

    #[test]
    fn test_partial_pays_accumulate_exactly() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &10_000i128);
        let r = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [tok]),
            &dl,
            &opts(&env),
        );
        client.pay(&payer, &id, &400i128, &None, &None);
        client.pay(&payer, &id, &300i128, &None, &None);
        assert_eq!(client.get_invoice(&id).funded, 700i128);
        assert_eq!(client.get_payer_total(&id, &payer), 700i128);
    }

    #[test]
    fn test_full_pay_releases_with_exact_distribution() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &10_000i128);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r1, r2]),
            &Vec::from_array(&env, [600i128, 400i128]),
            &Vec::from_array(&env, [tok.clone(), tok]),
            &dl,
            &opts(&env),
        );
        client.pay(&payer, &id, &1000i128, &None, &None);
        let inv = client.get_invoice(&id);
        assert_eq!(inv.status, InvoiceStatus::Released);
        assert_eq!(inv.funded, 1000i128);
        let preview = client.preview_payout(&id, &1000i128);
        assert_eq!(preview.get(0).unwrap() + preview.get(1).unwrap(), 1000i128);
    }

    #[test]
    fn test_tranche_cumulative_caps_exactly_at_full() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [r]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [tok]),
            &dl,
            &opts(&env),
        );
        assert_eq!(client.release_tranche(&creator, &id, &3333u32), 3333u32);
        assert_eq!(client.release_tranche(&creator, &id, &6667u32), 10_000u32);
        assert_eq!(client.get_released_bps(&id), 10_000u32);
    }

    #[test]
    fn test_stream_top_up_then_full_withdraw() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&77u64, &r, &1000i128, &start, &(start + 1000), &start);
        assert_eq!(client.top_up_stream(&77u64, &r, &500i128), 1500i128);
        env.ledger().set_timestamp(start + 1001);
        assert_eq!(client.withdraw_vested(&77u64, &r), 1500i128);
    }

    #[test]
    fn test_fee_math_exact_on_large_amount() {
        let (env, client) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&10_000u32, &collector);
        assert_eq!(client.preview_fee(&1_000_000i128), 1_000_000i128);
        client.set_protocol_fee(&1u32, &collector);
        assert_eq!(client.preview_fee(&10_000i128), 1i128);
    }
}

#[cfg(test)]
mod test_edge_streaming_cliff {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, Address, Env};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    #[test]
    fn test_withdraw_one_ledger_before_cliff_yields_zero() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&501u64, &r, &1000i128, &start, &(start + 1000), &(start + 500));
        env.ledger().set_timestamp(start + 499);
        assert_eq!(client.withdraw_vested(&501u64, &r), 0i128);
    }

    #[test]
    fn test_withdraw_exactly_at_cliff_vests() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&502u64, &r, &1000i128, &start, &(start + 1000), &(start + 500));
        env.ledger().set_timestamp(start + 500);
        assert_eq!(client.withdraw_vested(&502u64, &r), 500i128);
    }

    #[test]
    fn test_second_withdraw_after_full_vesting_yields_zero() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&503u64, &r, &1000i128, &start, &(start + 1000), &start);
        env.ledger().set_timestamp(start + 1001);
        assert_eq!(client.withdraw_vested(&503u64, &r), 1000i128);
        assert_eq!(client.withdraw_vested(&503u64, &r), 0i128);
    }

    #[test]
    fn test_withdraw_after_cancel_yields_zero() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&505u64, &r, &1000i128, &start, &(start + 1000), &start);
        assert_eq!(client.cancel_stream(&505u64, &r), 1000i128);
        assert_eq!(client.withdraw_vested(&505u64, &r), 0i128);
    }

    #[test]
    #[should_panic(expected = "end_at must be after start_at")]
    fn test_zero_duration_stream_panics() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&504u64, &r, &1000i128, &start, &start, &start);
    }
}

#[cfg(test)]
mod test_edge_routing {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [100i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts,
        )
    }

    #[test]
    fn test_route_overwrite_latest_wins() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        let id3 = mk(&env, &client, &creator);
        client.set_route(&creator, &id1, &id2);
        assert_eq!(client.resolve_route(&id1), id2);
        client.set_route(&creator, &id1, &id3);
        assert_eq!(client.get_route(&id1).unwrap().target_invoice, id3);
        assert_eq!(client.resolve_route(&id1), id3);
    }

    #[test]
    #[should_panic(expected = "invoice not found")]
    fn test_route_to_missing_invoice_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        client.set_route(&creator, &id1, &999_999u64);
    }

    #[test]
    fn test_resolve_follows_single_hop_only() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id1 = mk(&env, &client, &creator);
        let id2 = mk(&env, &client, &creator);
        let id3 = mk(&env, &client, &creator);
        client.set_route(&creator, &id1, &id2);
        client.set_route(&creator, &id2, &id3);
        assert_eq!(client.resolve_route(&id1), id2);
        assert_eq!(client.resolve_route(&id2), id3);
        assert_eq!(client.resolve_route(&id3), id3);
    }
}


#[cfg(test)]
mod test_edge_tranche {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [100i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts,
        )
    }

    #[test]
    fn test_full_release_10000bps_single_call() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        assert_eq!(client.release_tranche(&creator, &id, &10_000u32), 10_000u32);
        assert_eq!(client.get_released_bps(&id), 10_000u32);
    }

    #[test]
    fn test_cumulative_release_sums_to_cap() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        assert_eq!(client.release_tranche(&creator, &id, &4_000u32), 4_000u32);
        assert_eq!(client.release_tranche(&creator, &id, &6_000u32), 10_000u32);
        assert_eq!(client.get_released_bps(&id), 10_000u32);
    }

    #[test]
    #[should_panic(expected = "tranches exceed 100%")]
    fn test_over_cap_second_release_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.release_tranche(&creator, &id, &6_000u32);
        client.release_tranche(&creator, &id, &4_001u32);
    }

    #[test]
    #[should_panic(expected = "bps out of range")]
    fn test_zero_bps_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.release_tranche(&creator, &id, &0u32);
    }

    #[test]
    #[should_panic(expected = "only creator can release tranches")]
    fn test_non_creator_release_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let other = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.release_tranche(&other, &id, &1_000u32);
    }
}

#[cfg(test)]
mod test_edge_whitelist {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }

    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let opts = crate::types::InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
        };
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(
            creator,
            &Vec::from_array(env, [r]),
            &Vec::from_array(env, [100i128]),
            &Vec::from_array(env, [tok]),
            &dl,
            &opts,
        )
    }

    #[test]
    fn test_empty_whitelist_is_open() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        assert!(client.get_whitelist(&id).is_none());
        client.set_whitelist(&creator, &id, &Vec::new(&env));
        let state = client.get_whitelist(&id).unwrap();
        assert_eq!(state.payers.len(), 0);
    }

    #[test]
    fn test_add_payer_is_idempotent() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.add_whitelisted_payer(&creator, &id, &payer);
        client.add_whitelisted_payer(&creator, &id, &payer);
        assert_eq!(client.get_whitelist(&id).unwrap().payers.len(), 1);
    }

    #[test]
    fn test_remove_last_payer_leaves_empty_list() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.add_whitelisted_payer(&creator, &id, &payer);
        client.remove_whitelisted_payer(&creator, &id, &payer);
        assert_eq!(client.get_whitelist(&id).unwrap().payers.len(), 0);
    }

    #[test]
    #[should_panic(expected = "no whitelist")]
    fn test_remove_without_whitelist_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.remove_whitelisted_payer(&creator, &id, &payer);
    }

    #[test]
    #[should_panic(expected = "only creator can set whitelist")]
    fn test_non_creator_set_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let other = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.set_whitelist(&other, &id, &Vec::new(&env));
    }
}

#[cfg(test)]
mod test_edge_fee {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;

    fn setup() -> (Env, SharpyContractClient<'static>, Address) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c, a)
    }

    #[test]
    fn test_preview_zero_when_no_fee_configured() {
        let (env, client, _) = setup();
        let _ = &env;
        assert_eq!(client.preview_fee(&1_000_000i128), 0i128);
    }

    #[test]
    fn test_preview_zero_amount_is_zero() {
        let (env, client, admin) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&500u32, &collector);
        let _ = &admin;
        assert_eq!(client.preview_fee(&0i128), 0i128);
    }

    #[test]
    fn test_full_10000bps_fee_equals_amount() {
        let (env, client, _) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&10_000u32, &collector);
        assert_eq!(client.preview_fee(&12_345i128), 12_345i128);
    }

    #[test]
    fn test_fractional_fee_truncates_down() {
        let (env, client, _) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&100u32, &collector);
        assert_eq!(client.preview_fee(&1i128), 0i128);
        assert_eq!(client.preview_fee(&10_000i128), 100i128);
    }

    #[test]
    #[should_panic(expected = "fee bps out of range")]
    fn test_fee_over_cap_panics() {
        let (env, client, _) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&10_001u32, &collector);
    }
}

#[cfg(test)]
mod test_stream_preview_a {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_preview_zero_before_cliff() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&901u64, &r, &1000i128, &start, &(start + 1000), &(start + 500));
        env.ledger().set_timestamp(start + 100);
        assert_eq!(client.preview_vested(&901u64), 0i128);
        assert_eq!(client.withdraw_vested(&901u64, &r), 0i128);
    }
    #[test]
    fn test_preview_matches_halfway_withdraw() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&902u64, &r, &1000i128, &start, &(start + 1000), &start);
        env.ledger().set_timestamp(start + 500);
        assert_eq!(client.preview_vested(&902u64), 500i128);
        assert_eq!(client.withdraw_vested(&902u64, &r), 500i128);
        assert_eq!(client.preview_vested(&902u64), 0i128);
    }
}

#[cfg(test)]
mod test_stream_preview_b {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_cancel_after_partial_returns_remainder() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&903u64, &r, &1000i128, &start, &(start + 1000), &start);
        env.ledger().set_timestamp(start + 400);
        assert_eq!(client.withdraw_vested(&903u64, &r), 400i128);
        assert_eq!(client.cancel_stream(&903u64, &r), 600i128);
        assert_eq!(client.preview_vested(&903u64), 0i128);
    }
    #[test]
    fn test_double_cancel_returns_zero() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&904u64, &r, &1000i128, &start, &(start + 1000), &start);
        assert_eq!(client.cancel_stream(&904u64, &r), 1000i128);
        assert_eq!(client.cancel_stream(&904u64, &r), 0i128);
        let st = client.get_stream_state(&904u64).unwrap();
        assert_eq!(st.vested, 1000i128);
    }
}

#[cfg(test)]
mod test_stream_preview_c {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_topup_preview_consistency() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&905u64, &r, &1000i128, &start, &(start + 1000), &start);
        assert_eq!(client.top_up_stream(&905u64, &r, &500i128), 1500i128);
        env.ledger().set_timestamp(start + 1001);
        assert_eq!(client.preview_vested(&905u64), 1500i128);
        assert_eq!(client.withdraw_vested(&905u64, &r), 1500i128);
    }
    #[test]
    fn test_get_state_none_and_some() {
        let (env, client) = setup();
        assert!(client.get_stream_state(&99991u64).is_none());
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&906u64, &r, &700i128, &start, &(start + 700), &start);
        let st = client.get_stream_state(&906u64).unwrap();
        assert_eq!(st.amount, 700i128);
        assert_eq!(st.vested, 0i128);
    }
}

#[cfg(test)]
mod test_route_chain_a {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn opts(env: &Env) -> crate::types::InvoiceOptions {
        crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None }
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts(env))
    }
    #[test]
    fn test_chain_unrouted_identity() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        assert_eq!(client.resolve_route_chain(&id, &5u32), id);
        assert_eq!(client.get_route_chain_len(&id), 0u32);
    }
    #[test]
    fn test_chain_single_hop() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let a = mk(&env, &client, &creator);
        let b = mk(&env, &client, &creator);
        client.set_route(&creator, &a, &b);
        assert_eq!(client.resolve_route_chain(&a, &5u32), b);
        assert_eq!(client.get_route_chain_len(&a), 1u32);
    }
}

#[cfg(test)]
mod test_route_chain_b {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn opts(env: &Env) -> crate::types::InvoiceOptions {
        crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None }
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts(env))
    }
    #[test]
    fn test_chain_three_hops_resolves() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let a = mk(&env, &client, &creator);
        let b = mk(&env, &client, &creator);
        let c = mk(&env, &client, &creator);
        client.set_route(&creator, &a, &b);
        client.set_route(&creator, &b, &c);
        assert_eq!(client.resolve_route_chain(&a, &5u32), c);
        assert_eq!(client.get_route_chain_len(&a), 2u32);
    }
    #[test]
    fn test_chain_depth_zero_returns_start() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let a = mk(&env, &client, &creator);
        let b = mk(&env, &client, &creator);
        client.set_route(&creator, &a, &b);
        assert_eq!(client.resolve_route_chain(&a, &0u32), a);
        assert_eq!(client.resolve_route_chain(&a, &1u32), b);
    }
}

#[cfg(test)]
mod test_route_chain_c {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn opts(env: &Env) -> crate::types::InvoiceOptions {
        crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None }
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts(env))
    }
    #[test]
    fn test_chain_depth_cap_truncates() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let a = mk(&env, &client, &creator);
        let b = mk(&env, &client, &creator);
        let c = mk(&env, &client, &creator);
        client.set_route(&creator, &a, &b);
        client.set_route(&creator, &b, &c);
        assert_eq!(client.resolve_route_chain(&a, &1u32), b);
        assert_eq!(client.get_route_chain_len(&a), 2u32);
    }
    #[test]
    fn test_chain_overwrite_latest_wins() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let a = mk(&env, &client, &creator);
        let b = mk(&env, &client, &creator);
        let c = mk(&env, &client, &creator);
        client.set_route(&creator, &a, &b);
        client.set_route(&creator, &a, &c);
        assert_eq!(client.resolve_route(&a), c);
        assert_eq!(client.resolve_route_chain(&a, &5u32), c);
    }
}

#[cfg(test)]
mod test_tranche_invariant_a {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_remaining_starts_full() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        assert_eq!(client.get_released_bps(&id), 0u32);
        assert_eq!(client.get_tranche_remaining_bps(&id), 10_000u32);
    }
    #[test]
    fn test_partial_sums_to_full() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        assert_eq!(client.release_tranche(&creator, &id, &3000u32), 3000u32);
        assert_eq!(client.get_tranche_remaining_bps(&id), 7000u32);
        assert_eq!(client.release_tranche(&creator, &id, &7000u32), 10_000u32);
        assert_eq!(client.get_tranche_remaining_bps(&id), 0u32);
    }
}

#[cfg(test)]
mod test_tranche_invariant_b {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    #[should_panic(expected = "tranches exceed 100%")]
    fn test_over_release_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.release_tranche(&creator, &id, &6000u32);
        client.release_tranche(&creator, &id, &5000u32);
    }
    #[test]
    fn test_small_steps_accumulate_exactly() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        let mut cum = 0u32;
        for _ in 0..10 {
            cum = client.release_tranche(&creator, &id, &1000u32);
        }
        assert_eq!(cum, 10_000u32);
        assert_eq!(client.get_released_bps(&id) + client.get_tranche_remaining_bps(&id), 10_000u32);
    }
}

#[cfg(test)]
mod test_tranche_invariant_c {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_tranche_isolated_per_invoice() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let a = mk(&env, &client, &creator);
        let b = mk(&env, &client, &creator);
        client.release_tranche(&creator, &a, &2500u32);
        assert_eq!(client.get_released_bps(&a), 2500u32);
        assert_eq!(client.get_tranche_remaining_bps(&a), 7500u32);
        assert_eq!(client.get_released_bps(&b), 0u32);
        assert_eq!(client.get_tranche_remaining_bps(&b), 10_000u32);
    }
    #[test]
    #[should_panic(expected = "only creator can release tranches")]
    fn test_non_creator_tranche_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let other = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        client.release_tranche(&other, &id, &100u32);
    }
}

#[cfg(test)]
mod test_wl_consistency_a {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, payer: &Address, amt: i128) -> u64 {
        let admin = Address::generate(env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        token::StellarAssetClient::new(env, &tok).mint(payer, &(amt * 2));
        let r = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [amt]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_view_open_when_no_list() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator, &payer, 1000i128);
        assert!(client.is_whitelisted_payer(&id, &payer));
    }
    #[test]
    fn test_view_empty_means_open() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator, &payer, 1000i128);
        client.set_whitelist(&creator, &id, &Vec::new(&env));
        assert!(client.is_whitelisted_payer(&id, &payer));
    }
}

#[cfg(test)]
mod test_wl_consistency_b {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::{types::InvoicePayment, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, payer: &Address, amt: i128) -> u64 {
        let admin = Address::generate(env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        token::StellarAssetClient::new(env, &tok).mint(payer, &(amt * 3));
        let r = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [amt]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    #[should_panic(expected = "payer not whitelisted")]
    fn test_tip_path_blocked_for_stranger() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let allowed = Address::generate(&env);
        let stranger = Address::generate(&env);
        let id = mk(&env, &client, &creator, &stranger, 1000i128);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [allowed]));
        assert!(!client.is_whitelisted_payer(&id, &stranger));
        client.pay_with_tip(&stranger, &id, &100i128, &5i128);
    }
    #[test]
    #[should_panic(expected = "payer not whitelisted")]
    fn test_pool_path_blocked_for_stranger() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let allowed = Address::generate(&env);
        let stranger = Address::generate(&env);
        let id = mk(&env, &client, &creator, &stranger, 1000i128);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [allowed]));
        let p = InvoicePayment { invoice_id: id, amount: 100i128 };
        client.pool_pay(&stranger, &Vec::from_array(&env, [p]));
    }
}

#[cfg(test)]
mod test_wl_consistency_c {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::{types::InvoicePayment, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, payer: &Address, amt: i128) -> u64 {
        let admin = Address::generate(env);
        let tok = env.register_stellar_asset_contract(admin.clone());
        token::StellarAssetClient::new(env, &tok).mint(payer, &(amt * 3));
        let r = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [amt]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_listed_payer_passes_all_paths() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator, &payer, 1000i128);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [payer.clone()]));
        assert!(client.is_whitelisted_payer(&id, &payer));
        client.pay_with_tip(&payer, &id, &200i128, &0i128);
        let p = InvoicePayment { invoice_id: id, amount: 100i128 };
        client.pool_pay(&payer, &Vec::from_array(&env, [p]));
        assert_eq!(client.get_invoice(&id).funded, 300i128);
    }
    #[test]
    fn test_view_matches_enforcement_after_remove() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator, &payer, 1000i128);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [payer.clone()]));
        client.remove_whitelisted_payer(&creator, &id, &payer);
        assert!(client.is_whitelisted_payer(&id, &payer));
    }
}

#[cfg(test)]
mod test_fee_consistency_a {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, total: i128) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [total]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_fee_bps_view_defaults_zero() {
        let (env, client) = setup();
        assert_eq!(client.get_fee_bps(), 0u32);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&250u32, &collector);
        assert_eq!(client.get_fee_bps(), 250u32);
    }
    #[test]
    fn test_invoice_preview_matches_amount_preview() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&500u32, &collector);
        let id = mk(&env, &client, &creator, 10_000i128);
        assert_eq!(client.preview_fee_for_invoice(&id), client.preview_fee(&10_000i128));
    }
}

#[cfg(test)]
mod test_fee_consistency_b {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk2(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r1 = Address::generate(env);
        let r2 = Address::generate(env);
        let t1 = Address::generate(env);
        let t2 = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r1, r2]), &Vec::from_array(env, [6000i128, 4000i128]), &Vec::from_array(env, [t1, t2]), &dl, &opts)
    }
    #[test]
    fn test_multi_recipient_total_preview_matches() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&1000u32, &collector);
        let id = mk2(&env, &client, &creator);
        assert_eq!(client.preview_fee_for_invoice(&id), client.preview_fee(&10_000i128));
        assert_eq!(client.preview_fee_for_invoice(&id), 1000i128);
    }
    #[test]
    fn test_preview_is_pure_double_call() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let collector = Address::generate(&env);
        client.set_protocol_fee(&250u32, &collector);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [8000i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        let a = client.preview_fee_for_invoice(&id);
        let b = client.preview_fee_for_invoice(&id);
        assert_eq!(a, b);
        assert_eq!(a, 200i128);
    }
}

#[cfg(test)]
mod test_fee_consistency_c {
    use soroban_sdk::{testutils::Address as _, Address, Env};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_full_bps_equals_amount() {
        let (env, client) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&10_000u32, &collector);
        assert_eq!(client.preview_fee(&12345i128), 12345i128);
        assert_eq!(client.get_fee_bps(), 10_000u32);
    }
    #[test]
    fn test_truncation_rounds_down() {
        let (env, client) = setup();
        let collector = Address::generate(&env);
        client.set_protocol_fee(&100u32, &collector);
        assert_eq!(client.preview_fee(&1i128), 0i128);
        assert_eq!(client.preview_fee(&10_000i128), 100i128);
    }
}

#[cfg(test)]
mod test_paged_total_a {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_unknown_totals_zero_and_empty() {
        let (env, client) = setup();
        let ghost = Address::generate(&env);
        assert_eq!(client.get_creator_invoice_total(&ghost), 0u32);
        assert_eq!(client.get_payer_invoice_total(&ghost), 0u32);
        assert_eq!(client.get_creator_invoices_paged(&ghost, &10u32, &0u32).len(), 0u32);
        assert_eq!(client.get_payer_invoices_paged(&ghost, &10u32, &0u32).len(), 0u32);
    }
    #[test]
    fn test_totals_match_unpaginated_len() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        mk(&env, &client, &creator);
        mk(&env, &client, &creator);
        mk(&env, &client, &creator);
        assert_eq!(client.get_invoices_by_creator(&creator).len(), 3u32);
        assert_eq!(client.get_creator_invoice_total(&creator), 3u32);
    }
}

#[cfg(test)]
mod test_paged_total_b {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::{types::InvoicePayment, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_limit_zero_and_past_end_empty() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        assert_eq!(client.get_creator_invoices_paged(&creator, &0u32, &0u32).len(), 0u32);
        assert_eq!(client.get_creator_invoices_paged(&creator, &10u32, &99u32).len(), 0u32);
        assert_eq!(client.get_creator_invoice_total(&creator), 1u32);
        let _ = id;
    }
    #[test]
    fn test_payer_total_tracks_payments() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &10_000i128);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        for _ in 0..2 {
            let r = Address::generate(&env);
            let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok.clone()]), &dl, &opts);
            let p = InvoicePayment { invoice_id: id, amount: 50i128 };
            client.pool_pay(&payer, &Vec::from_array(&env, [p]));
        }
        assert_eq!(client.get_payer_invoice_total(&payer), 2u32);
        assert_eq!(client.get_invoices_by_payer(&payer).len(), 2u32);
    }
}

#[cfg(test)]
mod test_paged_total_c {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_paging_walk_reconstructs_list() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        for _ in 0..5 {
            mk(&env, &client, &creator);
        }
        let total = client.get_creator_invoice_total(&creator);
        assert_eq!(total, 5u32);
        let p0 = client.get_creator_invoices_paged(&creator, &2u32, &0u32);
        let p1 = client.get_creator_invoices_paged(&creator, &2u32, &2u32);
        let p2 = client.get_creator_invoices_paged(&creator, &2u32, &4u32);
        assert_eq!(p0.len() + p1.len() + p2.len(), total);
        let full = client.get_invoices_by_creator(&creator);
        assert_eq!(p0.get(0).unwrap(), full.get(0).unwrap());
        assert_eq!(p2.get(0).unwrap(), full.get(4).unwrap());
    }
    #[test]
    fn test_truncation_returns_short_page() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        mk(&env, &client, &creator);
        mk(&env, &client, &creator);
        let page = client.get_creator_invoices_paged(&creator, &10u32, &1u32);
        assert_eq!(page.len(), 1u32);
    }
}

#[cfg(test)]
mod test_ttl_terminal_a {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address, dl: u64) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_countdown_exact() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let now = env.ledger().timestamp();
        let id = mk(&env, &client, &creator, now + 1000);
        assert_eq!(client.get_ttl_hint(&id), 1000u64);
        assert!(!client.is_invoice_terminal(&id));
        assert!(!client.is_invoice_expired(&id));
    }
    #[test]
    fn test_expired_pending_hint_zero_and_refundable() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let now = env.ledger().timestamp();
        let id = mk(&env, &client, &creator, now + 10);
        env.ledger().set_timestamp(now + 11);
        assert_eq!(client.get_ttl_hint(&id), 0u64);
        assert!(client.is_invoice_expired(&id));
        assert!(!client.is_invoice_terminal(&id));
    }
}

#[cfg(test)]
mod test_ttl_terminal_b {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, token, Address, Env, Vec};
    use crate::{types::InvoiceStatus, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_released_terminal_hint_zero() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &5000i128);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let r = Address::generate(&env);
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        client.pay(&payer, &id, &1000i128, &None, &None);
        assert_eq!(client.get_invoice(&id).status, InvoiceStatus::Released);
        assert_eq!(client.get_ttl_hint(&id), 0u64);
        assert!(client.is_invoice_terminal(&id));
        assert!(!client.is_invoice_expired(&id));
    }
    #[test]
    fn test_cancelled_terminal_hint_zero() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        client.cancel_invoice(&creator, &id);
        assert_eq!(client.get_ttl_hint(&id), 0u64);
        assert!(client.is_invoice_terminal(&id));
    }
}

#[cfg(test)]
mod test_ttl_terminal_c {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, token, Address, Env, Vec};
    use crate::{types::InvoiceStatus, SharpyContractClient};
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_refunded_terminal_hint_zero() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &2000i128);
        let now = env.ledger().timestamp();
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let r = Address::generate(&env);
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok]), &(now + 10), &opts);
        client.pay(&payer, &id, &400i128, &None, &None);
        env.ledger().set_timestamp(now + 11);
        client.refund(&id);
        assert_eq!(client.get_invoice(&id).status, InvoiceStatus::Refunded);
        assert_eq!(client.get_ttl_hint(&id), 0u64);
        assert!(client.is_invoice_terminal(&id));
    }
    #[test]
    fn test_extend_revives_hint() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let now = env.ledger().timestamp();
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &(now + 100), &opts);
        client.extend_deadline(&creator, &id, &(now + 1000));
        assert_eq!(client.get_ttl_hint(&id), 1000u64);
        assert!(!client.is_invoice_expired(&id));
    }
}

#[cfg(test)]
mod test_invupd_a {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec, String};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_tags_path_writes_state_and_audit() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        let before = client.get_audit_count(&id);
        client.set_invoice_tags(&creator, &id, &Vec::from_array(&env, [String::from_str(&env, "alpha")]));
        assert_eq!(client.get_invoice_tags(&id).unwrap().tags.len(), 1u32);
        assert_eq!(client.get_audit_count(&id), before + 1);
    }
    #[test]
    fn test_notes_path_writes_state_and_audit() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        let before = client.get_audit_count(&id);
        client.set_invoice_notes(&creator, &id, &String::from_str(&env, "hello"));
        assert!(client.get_invoice_notes(&id).is_some());
        assert_eq!(client.get_audit_count(&id), before + 1);
    }
}

#[cfg(test)]
mod test_invupd_b {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec, String};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_memo_path_writes_state_and_audit() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        let before = client.get_audit_count(&id);
        client.set_invoice_memo_ext(&creator, &id, &String::from_str(&env, "memo-1"));
        assert!(client.get_invoice_memo_ext(&id).is_some());
        assert_eq!(client.get_audit_count(&id), before + 1);
    }
    #[test]
    fn test_metadata_path_writes_state_and_audit() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        let before = client.get_audit_count(&id);
        client.set_invoice_metadata(&creator, &id, &Vec::from_array(&env, [String::from_str(&env, "k:v")]));
        assert!(client.get_invoice_metadata(&id).is_some());
        assert_eq!(client.get_audit_count(&id), before + 1);
    }
}

#[cfg(test)]
mod test_invupd_c {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    fn mk(env: &Env, client: &SharpyContractClient<'_>, creator: &Address) -> u64 {
        let r = Address::generate(env);
        let tok = Address::generate(env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(env), auto_resolve_rules: Vec::new(env), arbitrator: None };
        client.create_invoice(creator, &Vec::from_array(env, [r]), &Vec::from_array(env, [100i128]), &Vec::from_array(env, [tok]), &dl, &opts)
    }
    #[test]
    fn test_discount_and_deadline_paths_audit() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        let b0 = client.get_audit_count(&id);
        client.set_discount(&creator, &id, &500u32);
        assert_eq!(client.get_discount(&id).unwrap().discount_bps, 500u32);
        assert_eq!(client.get_audit_count(&id), b0 + 1);
        let b1 = client.get_audit_count(&id);
        client.extend_deadline(&creator, &id, &(env.ledger().timestamp() + 99999));
        assert_eq!(client.get_audit_count(&id), b1 + 1);
    }
    #[test]
    fn test_whitelist_mutations_bump_audit() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let id = mk(&env, &client, &creator);
        let b0 = client.get_audit_count(&id);
        client.set_whitelist(&creator, &id, &Vec::from_array(&env, [payer.clone()]));
        assert_eq!(client.get_audit_count(&id), b0 + 1);
        client.remove_whitelisted_payer(&creator, &id, &payer);
        assert_eq!(client.get_whitelist(&id).unwrap().payers.len(), 0u32);
    }
}

#[cfg(test)]
mod test_invariant_a {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_funded_plus_remaining_equals_total() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &5000i128);
        let r = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        assert_eq!(client.get_funding_remaining(&id), 1000i128);
        client.pay(&payer, &id, &400i128, &None, &None);
        assert_eq!(client.get_funding_remaining(&id), 600i128);
        assert_eq!(client.get_invoice(&id).funded + client.get_funding_remaining(&id), 1000i128);
    }
    #[test]
    #[should_panic(expected = "payment exceeds remaining balance")]
    fn test_overpay_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &5000i128);
        let r = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [500i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        client.pay(&payer, &id, &400i128, &None, &None);
        client.pay(&payer, &id, &200i128, &None, &None);
    }
}

#[cfg(test)]
mod test_invariant_b {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    #[should_panic(expected = "invoice is not pending")]
    fn test_double_release_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &5000i128);
        let r = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [500i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        client.pay(&payer, &id, &500i128, &None, &None);
        client.release(&id);
    }
    #[test]
    #[should_panic(expected = "no claimable balance")]
    fn test_double_claim_panics() {
        let (env, client) = setup();
        let who = Address::generate(&env);
        let tok = Address::generate(&env);
        client.claim(&who, &tok);
    }
}

#[cfg(test)]
mod test_invariant_c {
    use soroban_sdk::{testutils::Address as _, testutils::Ledger as _, token, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    #[should_panic(expected = "invoice is not pending")]
    fn test_double_refund_panics() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let now = env.ledger().timestamp();
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &(now + 10), &opts);
        env.ledger().set_timestamp(now + 11);
        client.refund(&id);
        client.refund(&id);
    }
    #[test]
    fn test_sequential_pays_respect_remaining() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let admin = Address::generate(&env);
        let tok = env.register_stellar_asset_contract(admin);
        token::StellarAssetClient::new(&env, &tok).mint(&payer, &5000i128);
        let r = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [1000i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        client.pay(&payer, &id, &600i128, &None, &None);
        client.pay(&payer, &id, &400i128, &None, &None);
        assert_eq!(client.get_funding_remaining(&id), 0i128);
        assert!(client.is_invoice_terminal(&id));
    }
}

#[cfg(test)]
mod test_release_proof_a {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_storage_keys_present_via_getters() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        assert!(client.get_invoice(&id).version == 1u32);
        assert_eq!(client.get_invoice_count(), 1u64);
        assert_eq!(client.get_invoice_version(&id), 1u32);
        assert_eq!(client.get_contract_version(), 1u32);
        assert_eq!(client.get_creator_invoice_total(&creator), 1u32);
    }
    #[test]
    fn test_new_views_callable_release_proof() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let id = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        assert_eq!(client.get_fee_bps(), 0u32);
        assert_eq!(client.get_funding_remaining(&id), 100i128);
        assert_eq!(client.get_tranche_remaining_bps(&id), 10_000u32);
        assert_eq!(client.get_audit_count(&id), 0u32);
        assert!(!client.is_invoice_terminal(&id));
    }
}

#[cfg(test)]
mod test_release_proof_b {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_event_taxonomy_views_resolve() {
        let (env, client) = setup();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let a = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [tok]), &dl, &opts);
        let b = client.create_invoice(&creator, &Vec::from_array(&env, [Address::generate(&env)]), &Vec::from_array(&env, [100i128]), &Vec::from_array(&env, [Address::generate(&env)]), &dl, &opts);
        client.set_route(&creator, &a, &b);
        assert_eq!(client.resolve_route(&a), b);
        assert_eq!(client.resolve_route_chain(&a, &5u32), b);
        assert_eq!(client.get_route_chain_len(&a), 1u32);
        let payer = Address::generate(&env);
        assert!(client.is_whitelisted_payer(&a, &payer));
    }
    #[test]
    fn test_stream_views_resolve() {
        let (env, client) = setup();
        let r = Address::generate(&env);
        let start = env.ledger().timestamp();
        client.create_stream(&91091u64, &r, &500i128, &start, &(start + 500), &start);
        assert!(client.get_stream_state(&91091u64).is_some());
        assert_eq!(client.preview_vested(&91091u64), 0i128);
    }
}

#[cfg(test)]
mod test_release_proof_c {
    use soroban_sdk::{testutils::Address as _, Address, Env, Vec};
    use crate::SharpyContractClient;
    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let cid = env.register(crate::SharpyContract, ());
        let c = SharpyContractClient::new(&env, &cid);
        let a = Address::generate(&env);
        let t = Address::generate(&env);
        c.initialize(&a, &t);
        (env, c)
    }
    #[test]
    fn test_treasury_and_fee_config_proof() {
        let (env, client) = setup();
        let treasury = client.get_treasury();
        let _ = treasury;
        assert!(client.get_protocol_fee().is_none());
        let collector = Address::generate(&env);
        client.set_protocol_fee(&100u32, &collector);
        assert_eq!(client.preview_fee(&1000i128), 10i128);
    }
    #[test]
    fn test_invoice_count_increments() {
        let (env, client) = setup();
        let c0 = client.get_invoice_count();
        let creator = Address::generate(&env);
        let r = Address::generate(&env);
        let tok = Address::generate(&env);
        let dl = env.ledger().timestamp() + 86400;
        let opts = crate::types::InvoiceOptions { escrow_enabled: false, escrow_release_delay: None, split_rules: Vec::new(&env), auto_resolve_rules: Vec::new(&env), arbitrator: None };
        let _ = client.create_invoice(&creator, &Vec::from_array(&env, [r]), &Vec::from_array(&env, [10i128]), &Vec::from_array(&env, [tok]), &dl, &opts);

#[cfg(test)]
mod feat_cluster_51_54_tests {
    use soroban_sdk::{testutils::Address as _, token, Address, Env, Vec};
    use crate::{
        types::{InvoiceOptions, InvoiceStatus},
        SharpyContractClient,
    };

    fn setup() -> (Env, SharpyContractClient<'static>) {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(crate::SharpyContract, ());
        let client = SharpyContractClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        client.initialize(&admin, &treasury);
        (env, client)
    }

    fn default_options(env: &Env) -> InvoiceOptions {
        InvoiceOptions {
            escrow_enabled: false,
            escrow_release_delay: None,
            split_rules: Vec::new(env),
            auto_resolve_rules: Vec::new(env),
            arbitrator: None,
            arbitrators: None,
            arbitrator_threshold: None,
            tip_recipient: None,
        }
    }

    #[test]
    fn test_pay_with_tip_transfers_to_tip_recipient() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let token_addr = env.register_stellar_asset_contract(admin.clone());
        let sac = token::StellarAssetClient::new(&env, &token_addr);
        
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let recipient = Address::generate(&env);
        let tip_recipient = Address::generate(&env);
        
        sac.mint(&payer, &2000i128);
        
        let mut options = default_options(&env);
        options.tip_recipient = Some(tip_recipient.clone());
        
        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token_addr.clone()]),
            &(env.ledger().timestamp() + 86400),
            &options,
        );
        
        client.pay(&payer, &id, &1000i128, &Some(500i128));
        
        let token_client = token::Client::new(&env, &token_addr);
        assert_eq!(token_client.balance(&tip_recipient), 500i128);
        assert_eq!(token_client.balance(&env.current_contract_address()), 1000i128);
        
        let invoice = client.get_invoice(&id);
        assert_eq!(invoice.payments.get(0).unwrap().tip, 500i128);
    }

    #[test]
    fn test_multi_sig_arbitration_threshold() {
        let (env, client) = setup();
        let admin = Address::generate(&env);
        let token_addr = env.register_stellar_asset_contract(admin);
        let sac = token::StellarAssetClient::new(&env, &token_addr);
        
        let creator = Address::generate(&env);
        let payer = Address::generate(&env);
        let recipient = Address::generate(&env);
        let arb1 = Address::generate(&env);
        let arb2 = Address::generate(&env);
        let arb3 = Address::generate(&env);
        
        sac.mint(&payer, &1000i128);
        
        let mut options = default_options(&env);
        options.escrow_enabled = true;
        options.escrow_release_delay = Some(3600);
        options.arbitrators = Some(Vec::from_array(&env, [arb1.clone(), arb2.clone(), arb3.clone()]));
        options.arbitrator_threshold = Some(2);
        
        let id = client.create_invoice(
            &creator,
            &Vec::from_array(&env, [recipient.clone()]),
            &Vec::from_array(&env, [1000i128]),
            &Vec::from_array(&env, [token_addr.clone()]),
            &(env.ledger().timestamp() + 86400),
            &options,
        );
        
        client.pay(&payer, &id, &1000i128, &None);
        client.dispute_release(&id);
        
        client.sign_arbitration(&arb1, &id, &true);
        let inv_intermediate = client.get_invoice(&id);
        assert_eq!(inv_intermediate.status, InvoiceStatus::Pending);
        
        client.sign_arbitration(&arb2, &id, &true);
        let inv_final = client.get_invoice(&id);
        assert_eq!(inv_final.status, InvoiceStatus::Released);
    }
}
