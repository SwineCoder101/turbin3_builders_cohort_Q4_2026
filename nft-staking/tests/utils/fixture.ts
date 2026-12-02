import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { Keypair, PublicKey, SystemProgram } from "@solana/web3.js";
import {
  ASSOCIATED_TOKEN_PROGRAM_ID,
  TOKEN_PROGRAM_ID,
  getAssociatedTokenAddressSync,
  getMint,
} from "@solana/spl-token";
import { createUmi } from "@metaplex-foundation/umi-bundle-defaults";
import { publicKey as umiPk } from "@metaplex-foundation/umi";
import {
  MPL_CORE_PROGRAM_ID,
  fetchAsset,
  fetchCollection,
  mplCore,
} from "@metaplex-foundation/mpl-core";
import { NftStaking } from "../../target/types/nft_staking";

const MPL_CORE = new PublicKey(MPL_CORE_PROGRAM_ID.toString());

export type ValidationResult = "approved" | "rejected" | "pass";

/**
 * Everything a staking test needs: keypairs, PDAs, one-line instruction
 * senders and readers for on-chain state.
 *
 * Each fixture gets its own fresh collection, so spec files are independent.
 * Instruction/readers that act on an NFT default to `accounts.nft` but accept
 * any other minted NFT keypair.
 */
export function createStakingFixture() {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.nftStaking as Program<NftStaking>;
  const connection = provider.connection;
  const user = provider.wallet.publicKey;
  const umi = createUmi(connection.rpcEndpoint).use(mplCore());

  // ---------- accounts ----------
  const collection = Keypair.generate();
  const nft = Keypair.generate();

  const pda = (...seeds: Buffer[]) =>
    PublicKey.findProgramAddressSync(seeds, program.programId)[0];
  const updateAuthority = pda(
    Buffer.from("update_authority"),
    collection.publicKey.toBuffer()
  );
  const config = pda(Buffer.from("config"), collection.publicKey.toBuffer());
  const rewardsMint = pda(Buffer.from("rewards"), config.toBuffer());
  const oracle = pda(Buffer.from("oracle"), collection.publicKey.toBuffer());
  const rewardsAta = (owner: PublicKey) =>
    getAssociatedTokenAddressSync(
      rewardsMint,
      owner,
      false,
      TOKEN_PROGRAM_ID,
      ASSOCIATED_TOKEN_PROGRAM_ID
    );
  const userRewardsAta = rewardsAta(user);

  // ---------- program constants (read from the IDL) ----------
  const idlConst = (name: string) => {
    // Anchor's TS client camel-cases IDL names (BURN_BONUS -> burnBonus).
    const norm = (s: string) => s.replace(/_/g, "").toLowerCase();
    const c = program.idl.constants?.find((c) => norm(c.name) === norm(name));
    if (!c) throw new Error(`constant ${name} not in IDL`);
    return c.value.replace(/^"|"$/g, "");
  };
  const constants = {
    BURN_BONUS: BigInt(idlConst("BURN_BONUS")),
    CRANK_REWARD: BigInt(idlConst("CRANK_REWARD")),
    TOTAL_STAKED_KEY: idlConst("TOTAL_STAKED_KEY"),
    LAST_CLAIMED_AT_KEY: idlConst("LAST_CLAIMED_AT_KEY"),
    TRANSFER_WINDOW_START_HOUR: Number(idlConst("TRANSFER_WINDOW_START_HOUR")),
    TRANSFER_WINDOW_END_HOUR: Number(idlConst("TRANSFER_WINDOW_END_HOUR")),
  };

  /**
   * Some instructions take no args, so re-sending one within the same blockhash
   * produces an identical (duplicate) signature. Wait for a fresh one first.
   */
  let lastBlockhash = "";
  const freshBlockhash = async () => {
    for (;;) {
      const { blockhash } = await connection.getLatestBlockhash();
      if (blockhash !== lastBlockhash) return (lastBlockhash = blockhash);
      await new Promise((r) => setTimeout(r, 100));
    }
  };

  /** Accounts shared by every reward-paying NFT instruction. */
  const rewardAccounts = (asset: Keypair) => ({
    user,
    updateAuthority,
    config,
    rewardsMint,
    userRewardsAta,
    nft: asset.publicKey,
    collection: collection.publicKey,
    mplCoreProgram: MPL_CORE,
    systemProgram: SystemProgram.programId,
    tokenProgram: TOKEN_PROGRAM_ID,
    associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
  });

  // ---------- instructions ----------
  const ix = {
    createCollection: (
      name = "Test Collection",
      uri = "https://example.com/collection"
    ) =>
      program.methods
        .createCollection(name, uri)
        .accountsPartial({
          payer: user,
          collection: collection.publicKey,
          updateAuthority,
          systemProgram: SystemProgram.programId,
          mplCoreProgram: MPL_CORE,
        })
        .signers([collection])
        .rpc(),

    mintNft: (
      asset: Keypair = nft,
      name = "Test NFT",
      uri = "https://example.com/nft"
    ) =>
      program.methods
        .mintNft(name, uri)
        .accountsPartial({
          user,
          nft: asset.publicKey,
          collection: collection.publicKey,
          updateAuthority,
          systemProgram: SystemProgram.programId,
          mplCoreProgram: MPL_CORE,
        })
        .signers([asset])
        .rpc(),

    initConfig: (pointsPerStake: number, freezePeriodDays: number) =>
      program.methods
        .initConfig(pointsPerStake, freezePeriodDays)
        .accountsPartial({
          admin: user,
          collection: collection.publicKey,
          updateAuthority,
          config,
          rewardsMint,
          systemProgram: SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc(),

    stake: async (asset: Keypair = nft) => {
      await freshBlockhash();
      return program.methods
        .stake()
        .accountsPartial({
          user,
          updateAuthority,
          config,
          nft: asset.publicKey,
          collection: collection.publicKey,
          mplCoreProgram: MPL_CORE,
          systemProgram: SystemProgram.programId,
        })
        .rpc();
    },

    unstake: async (asset: Keypair = nft) => {
      await freshBlockhash();
      return program.methods
        .unstake()
        .accountsPartial(rewardAccounts(asset))
        .rpc();
    },

    // ----- Task 1 -----

    claimRewards: async (asset: Keypair = nft) => {
      await freshBlockhash();
      return program.methods
        .claimRewards()
        .accountsPartial(rewardAccounts(asset))
        .rpc();
    },

    /** `signer` defaults to the provider wallet; pass another keypair to act as someone else. */
    burnStakedNft: async (asset: Keypair = nft, signer?: Keypair) => {
      await freshBlockhash();
      const accounts = signer
        ? {
            ...rewardAccounts(asset),
            user: signer.publicKey,
            userRewardsAta: rewardsAta(signer.publicKey),
          }
        : rewardAccounts(asset);
      return program.methods
        .burnStakedNft()
        .accountsPartial(accounts)
        .signers(signer ? [signer] : [])
        .rpc();
    },

    // ----- Task 2 -----

    initOracle: () =>
      program.methods
        .initOracle()
        .accountsPartial({
          payer: user,
          collection: collection.publicKey,
          oracle,
          systemProgram: SystemProgram.programId,
        })
        .rpc(),

    addOraclePlugin: () =>
      program.methods
        .addOraclePlugin()
        .accountsPartial({
          payer: user,
          updateAuthority,
          collection: collection.publicKey,
          oracle,
          mplCoreProgram: MPL_CORE,
          systemProgram: SystemProgram.programId,
        })
        .rpc(),

    /** `signer` defaults to the provider wallet; pass another keypair to crank as someone else. */
    updateOracle: async (signer?: Keypair) => {
      await freshBlockhash();
      const cranker = signer?.publicKey ?? user;
      return program.methods
        .updateOracle()
        .accountsPartial({
          cranker,
          collection: collection.publicKey,
          oracle,
          config,
          rewardsMint,
          crankerRewardsAta: rewardsAta(cranker),
          systemProgram: SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
          associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        })
        .signers(signer ? [signer] : [])
        .rpc();
    },

    /** `signer` defaults to the provider wallet; pass another keypair to act as someone else. */
    transferNft: async (
      newOwner: PublicKey,
      asset: Keypair = nft,
      signer?: Keypair
    ) => {
      await freshBlockhash();
      return program.methods
        .transferNft()
        .accountsPartial({
          user: signer?.publicKey ?? user,
          newOwner,
          nft: asset.publicKey,
          collection: collection.publicKey,
          oracle,
          mplCoreProgram: MPL_CORE,
          systemProgram: SystemProgram.programId,
        })
        .signers(signer ? [signer] : [])
        .rpc();
    },
  };

  // ---------- composite setup steps ----------
  const setup = {
    /** Create the collection and its staking config. */
    collection: async (pointsPerStake: number, freezePeriodDays: number) => {
      await ix.createCollection();
      await ix.initConfig(pointsPerStake, freezePeriodDays);
    },

    /** Mint a fresh NFT into the collection and return its keypair. */
    newNft: async () => {
      const asset = Keypair.generate();
      await ix.mintNft(asset);
      return asset;
    },

    /** Mint a fresh NFT and stake it. */
    stakedNft: async () => {
      const asset = await setup.newNft();
      await ix.stake(asset);
      return asset;
    },

    /** Init the oracle and attach it to the collection as an external plugin. */
    oracle: async () => {
      await ix.initOracle();
      await ix.addOraclePlugin();
    },
  };

  // ---------- readers ----------
  const fetchNft = (asset: Keypair = nft) =>
    fetchAsset(umi, umiPk(asset.publicKey.toBase58()));
  const fetchCol = () =>
    fetchCollection(umi, umiPk(collection.publicKey.toBase58()));

  const read = {
    collection: fetchCol,
    nft: fetchNft,
    config: () => program.account.config.fetch(config),
    rewardsMint: () => getMint(connection, rewardsMint),

    /** Value of an Attributes-plugin entry on an NFT, if present. */
    attribute: async (key: string, asset: Keypair = nft) =>
      (await fetchNft(asset)).attributes?.attributeList.find(
        (a) => a.key === key
      )?.value,

    /** Value of an Attributes-plugin entry on the Collection, if present. */
    collectionAttribute: async (key: string) =>
      (await fetchCol()).attributes?.attributeList.find((a) => a.key === key)
        ?.value,

    isFrozen: async (asset: Keypair = nft) =>
      (await fetchNft(asset)).freezeDelegate?.frozen ?? false,

    owner: async (asset: Keypair = nft) =>
      new PublicKey((await fetchNft(asset)).owner.toString()),

    /** False once the asset has been burned (or never existed). */
    nftExists: async (asset: Keypair = nft) => {
      try {
        await fetchNft(asset);
        return true;
      } catch {
        return false;
      }
    },

    /** Reward token balance in base units (0 if the ATA doesn't exist yet). */
    rewardsBalance: async (owner: PublicKey = user) => {
      const ata = rewardsAta(owner);
      if (!(await connection.getAccountInfo(ata))) return 0n;
      const bal = await connection.getTokenAccountBalance(ata);
      return BigInt(bal.value.amount);
    },

    oracle: () => program.account.oracle.fetch(oracle),

    /** The oracle's Transfer validation result, or undefined if uninitialized. */
    oracleTransferState: async (): Promise<ValidationResult | undefined> => {
      const { validation } = await program.account.oracle.fetch(oracle);
      if (!validation.v1) return undefined;
      return Object.keys(validation.v1.transfer)[0] as ValidationResult;
    },

    /** Oracle external plugin adapters attached to the collection. */
    collectionOracles: async () => (await fetchCol()).oracles ?? [],
  };

  return {
    program,
    connection,
    user,
    constants,
    accounts: {
      collection,
      nft,
      updateAuthority,
      config,
      rewardsMint,
      userRewardsAta,
      oracle,
    },
    ix,
    setup,
    read,
  };
}

export type StakingFixture = ReturnType<typeof createStakingFixture>;
