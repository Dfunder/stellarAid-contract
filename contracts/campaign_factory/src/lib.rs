#![no_std]

use soroban_sdk::{
    contract, contractclient, contracterror, contractimpl, contracttype, Address, Bytes, BytesN,
    Env, Symbol, Vec,
};

#[contracttype]
pub enum DataKey {
    Admin,
    Initialized,
    Campaigns,
    CampaignWasmHash,
    /// `creator` → `Vec<Address>` of campaign contracts they deployed.
    /// Maintained in `deploy_campaign` so `get_campaigns_by_creator` can
    /// answer without scanning the whole registry (issue #1097).
    CampaignsByCreator(Address),
}

/// Maximum number of campaigns the factory registry holds. Keeps the
/// instance-stored `Campaigns` entry from growing without bound and turning
/// every deploy into an eventually-failing O(n) rewrite.
pub const MAX_CAMPAIGNS: u32 = 500;

/// Maximum byte length for the deploy `_params` payload.
pub const MAX_PARAMS_LEN: u32 = 4_096;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CampaignDeployedEvent {
    pub creator: Address,
    pub contract: Address,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum CampaignFactoryError {
    /// The factory has already been initialized; `initialize` may only run once.
    AlreadyInitialized = 1,
    /// The factory has not been initialized yet; admin-gated entry points fail
    /// with this until `initialize` has been called.
    NotInitialized = 2,
    /// The campaign Wasm hash has not been set, so no campaign can be deployed.
    WasmHashNotSet = 3,
    /// The caller is not the factory admin.
    Unauthorized = 4,
    /// The campaign registry is at [`MAX_CAMPAIGNS`]; deploy fails with this
    /// typed error instead of a host trap once the entry approaches
    /// ledger-entry size.
    RegistryFull = 5,
    /// The deploy `_params` payload is empty or exceeds [`MAX_PARAMS_LEN`].
    InvalidParams = 6,
}

#[contractclient(name = "CampaignContractClient")]
trait CampaignContractTrait {
    fn get_admin(env: Env) -> Address;
}

fn read_campaigns(env: &Env) -> Vec<Address> {
    env.storage()
        .instance()
        .get(&DataKey::Campaigns)
        .unwrap_or_else(|| Vec::new(env))
}

fn require_admin(env: &Env, admin: &Address) -> Result<(), CampaignFactoryError> {
    let stored: Address = env
        .storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(CampaignFactoryError::NotInitialized)?;
    if stored == *admin {
        Ok(())
    } else {
        Err(CampaignFactoryError::Unauthorized)
    }
}

#[contract]
pub struct CampaignFactory;

#[contractimpl]
impl CampaignFactory {
    pub fn initialize(env: Env, admin: Address) -> Result<(), CampaignFactoryError> {
        admin.require_auth();
        shared::initialization::ensure_not_initialized(
            &env,
            &DataKey::Initialized,
            CampaignFactoryError::AlreadyInitialized,
        )?;
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Initialized, &true);
        env.storage()
            .instance()
            .set(&DataKey::Campaigns, &Vec::<Address>::new(&env));
        shared::version::seed(&env, env!("CARGO_PKG_VERSION"));
        Ok(())
    }

    pub fn update_wasm_hash(
        env: Env,
        admin: Address,
        hash: BytesN<32>,
    ) -> Result<(), CampaignFactoryError> {
        require_admin(&env, &admin)?;
        admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::CampaignWasmHash, &hash);
        Ok(())
    }

    pub fn get_wasm_hash(env: Env) -> Option<BytesN<32>> {
        env.storage().instance().get(&DataKey::CampaignWasmHash)
    }

    pub fn get_version(env: Env) -> shared::upgrade::ContractVersion {
        shared::version::query(&env, env!("CARGO_PKG_VERSION"))
    }

    pub fn get_version_metadata(env: Env) -> shared::version::VersionMetadata {
        shared::version::query_metadata(&env, env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
    }

    pub fn is_version_compatible(env: Env, major: u32, minor: u32, patch: u32) -> bool {
        shared::version::query(&env, env!("CARGO_PKG_VERSION")).is_compatible_with(
            &shared::upgrade::ContractVersion {
                major,
                minor,
                patch,
            },
        )
    }

    pub fn deploy_campaign(
        env: Env,
        creator: Address,
        params: Bytes,
    ) -> Result<Address, CampaignFactoryError> {
        if !env.storage().instance().has(&DataKey::Initialized) {
            return Err(CampaignFactoryError::NotInitialized);
        }
        let hash: BytesN<32> = env
            .storage()
            .instance()
            .get(&DataKey::CampaignWasmHash)
            .ok_or(CampaignFactoryError::WasmHashNotSet)?;

        creator.require_auth();

        if params.is_empty() || params.len() > MAX_PARAMS_LEN {
            return Err(CampaignFactoryError::InvalidParams);
        }

        let campaigns = read_campaigns(&env);
        if campaigns.len() >= MAX_CAMPAIGNS {
            return Err(CampaignFactoryError::RegistryFull);
        }

        let salt = env.crypto().sha256(&params).to_bytes();
        let contract_id = env
            .deployer()
            .with_address(creator.clone(), salt)
            .deploy(hash);

        let mut campaigns = campaigns;
        campaigns.push_back(contract_id.clone());
        env.storage()
            .instance()
            .set(&DataKey::Campaigns, &campaigns);

        // Reverse index: creator -> their campaigns, so lookups by creator do
        // not scan the whole registry (issue #1097).
        let mut creator_campaigns: Vec<Address> = env
            .storage()
            .instance()
            .get(&DataKey::CampaignsByCreator(creator.clone()))
            .unwrap_or_else(|| Vec::new(&env));
        creator_campaigns.push_back(contract_id.clone());
        env.storage()
            .instance()
            .set(&DataKey::CampaignsByCreator(creator), &creator_campaigns);

        env.events().publish(
            (Symbol::new(&env, "campaign_deployed"),),
            CampaignDeployedEvent {
                creator: creator.clone(),
                contract: contract_id.clone(),
            },
        );

        Ok(contract_id)
    }

    /// Every campaign deployed through this factory, in deployment order.
    ///
    /// Unbounded: `deploy_campaign` appends to the registry for the life of the
    /// factory. Prefer [`get_all_campaigns_page`](Self::get_all_campaigns_page),
    /// which bounds the response with `shared::pagination`. Kept for callers
    /// that already rely on the unbounded shape.
    pub fn get_all_campaigns(env: Env) -> Vec<Address> {
        read_campaigns(&env)
    }

    /// A bounded page of the campaign registry, plus its `PageInfo`.
    ///
    /// A page spans at most `shared::pagination::MAX_LIMIT` campaigns however
    /// large `limit` is. A `limit` of `0` yields the default page size rather
    /// than an empty result, and an `offset` past the end is an empty page
    /// rather than an error, so a client can page to the end without reading a
    /// count first.
    pub fn get_all_campaigns_page(
        env: Env,
        offset: u32,
        limit: u32,
    ) -> (Vec<Address>, shared::pagination::PageInfo) {
        let campaigns = read_campaigns(&env);
        shared::pagination::paginated(&env, &campaigns, offset, limit)
    }

    /// Every campaign in the registry whose admin is `creator`, read from the
    /// per-creator reverse index maintained in `deploy_campaign` — no
    /// full-registry scan or per-campaign cross-contract calls (issue #1097).
    pub fn get_campaigns_by_creator(env: Env, creator: Address) -> Vec<Address> {
        env.storage()
            .instance()
            .get(&DataKey::CampaignsByCreator(creator))
            .unwrap_or_else(|| Vec::new(&env))
    }

    /// A bounded page of `creator`'s campaigns, plus its `PageInfo`.
    pub fn get_campaigns_by_creator_page(
        env: Env,
        creator: Address,
        offset: u32,
        limit: u32,
    ) -> (Vec<Address>, shared::pagination::PageInfo) {
        let matched = Self::get_campaigns_by_creator(env, creator);
        shared::pagination::paginated(&env, &matched, offset, limit)
    }
}

#[cfg(test)]
mod test;
