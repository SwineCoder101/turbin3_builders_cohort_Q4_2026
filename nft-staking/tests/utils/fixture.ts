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

/**
 * Everything a staking test needs: keypairs, PDAs, one-line instruction
 * senders and readers for on-chain state.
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
  const userRewardsAta = getAssociatedTokenAddressSync(
    rewardsMint,
    user,
    false,
    TOKEN_PROGRAM_ID,
    ASSOCIATED_TOKEN_PROGRAM_ID
  );

  /**
   * stake/unstake take no args, so re-sending one within the same blockhash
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

    mintNft: (name = "Test NFT", uri = "https://example.com/nft") =>
      program.methods
        .mintNft(name, uri)
        .accountsPartial({
          user,
          nft: nft.publicKey,
          collection: collection.publicKey,
          updateAuthority,
          systemProgram: SystemProgram.programId,
          mplCoreProgram: MPL_CORE,
        })
        .signers([nft])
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

    stake: async () => {
      await freshBlockhash();
      return program.methods
        .stake()
        .accountsPartial({
          user,
          updateAuthority,
          config,
          nft: nft.publicKey,
          collection: collection.publicKey,
          mplCoreProgram: MPL_CORE,
          systemProgram: SystemProgram.programId,
        })
        .rpc();
    },

    unstake: async () => {
      await freshBlockhash();
      return program.methods
        .unstake()
        .accountsPartial({
          user,
          updateAuthority,
          config,
          rewardsMint,
          userRewardsAta,
          nft: nft.publicKey,
          collection: collection.publicKey,
          mplCoreProgram: MPL_CORE,
          systemProgram: SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
          associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        })
        .rpc();
    },
  };

  // ---------- readers ----------
  const fetchNft = () => fetchAsset(umi, umiPk(nft.publicKey.toBase58()));

  const read = {
    collection: () =>
      fetchCollection(umi, umiPk(collection.publicKey.toBase58())),
    nft: fetchNft,
    config: () => program.account.config.fetch(config),
    rewardsMint: () => getMint(connection, rewardsMint),

    /** Value of an Attributes-plugin entry on the NFT, if present. */
    attribute: async (key: string) =>
      (await fetchNft()).attributes?.attributeList.find((a) => a.key === key)
        ?.value,

    isFrozen: async () => (await fetchNft()).freezeDelegate?.frozen ?? false,

    /** User's reward token balance in base units (0 if the ATA doesn't exist yet). */
    rewardsBalance: async () => {
      if (!(await connection.getAccountInfo(userRewardsAta))) return 0n;
      const bal = await connection.getTokenAccountBalance(userRewardsAta);
      return BigInt(bal.value.amount);
    },
  };

  return {
    program,
    connection,
    user,
    accounts: {
      collection,
      nft,
      updateAuthority,
      config,
      rewardsMint,
      userRewardsAta,
    },
    ix,
    read,
  };
}

export type StakingFixture = ReturnType<typeof createStakingFixture>;
