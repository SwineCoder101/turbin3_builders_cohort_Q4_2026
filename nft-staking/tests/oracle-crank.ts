import * as anchor from "@coral-xyz/anchor";
import { expect } from "chai";
import {
  Keypair,
  LAMPORTS_PER_SOL,
  PublicKey,
  SystemProgram,
} from "@solana/web3.js";
import { createUmi } from "@metaplex-foundation/umi-bundle-defaults";
import { generateSigner, keypairIdentity } from "@metaplex-foundation/umi";
import { createCollection, mplCore } from "@metaplex-foundation/mpl-core";
import {
  createStakingFixture,
  expectAnchorError,
  expectTxFailure,
  timeTravelToUtcHour,
} from "./utils";

const POINTS_PER_STAKE = 10_000_000;
const FREEZE_PERIOD_DAYS = 7;

describe("Task 2: init_oracle and update_oracle", () => {
  const { connection, constants, program, user, ix, setup, read } =
    createStakingFixture();
  const { TRANSFER_WINDOW_START_HOUR: OPEN, TRANSFER_WINDOW_END_HOUR: CLOSE } =
    constants;

  before(async () => {
    await setup.collection(POINTS_PER_STAKE, FREEZE_PERIOD_DAYS);
    await timeTravelToUtcHour(connection, OPEN);
  });

  describe("init_oracle", () => {
    it("sets Transfer to approved inside the window, everything else to pass", async () => {
      await ix.initOracle();

      expect(await read.oracleTransferState()).to.eq("approved");
      const { validation } = await read.oracle();
      expect(Object.keys(validation.v1.create)[0]).to.eq("pass");
      expect(Object.keys(validation.v1.burn)[0]).to.eq("pass");
      expect(Object.keys(validation.v1.update)[0]).to.eq("pass");
    });

    it("cannot be initialised twice", async () => {
      await expectTxFailure(ix.initOracle());
    });

    it("rejects a collection not controlled by the program", async () => {
      // A Core collection whose update authority is the wallet, not our PDA.
      const payer = (anchor.getProvider() as anchor.AnchorProvider).wallet
        .payer as Keypair;
      const umi = createUmi(connection.rpcEndpoint).use(mplCore());
      umi.use(
        keypairIdentity(umi.eddsa.createKeypairFromSecretKey(payer.secretKey))
      );
      const foreign = generateSigner(umi);
      await createCollection(umi, {
        collection: foreign,
        name: "Foreign",
        uri: "https://example.com/foreign",
      }).sendAndConfirm(umi);

      const foreignKey = new PublicKey(foreign.publicKey.toString());
      const [oracle] = PublicKey.findProgramAddressSync(
        [Buffer.from("oracle"), foreignKey.toBuffer()],
        program.programId
      );
      await expectAnchorError(
        program.methods
          .initOracle()
          .accountsPartial({
            payer: user,
            collection: foreignKey,
            oracle,
            systemProgram: SystemProgram.programId,
          })
          .rpc(),
        "InvalidAuthority"
      );
    });
  });

  describe("update_oracle", () => {
    it("rejects a crank inside the window (already approved)", async () => {
      const before = await read.rewardsBalance();
      await expectAnchorError(ix.updateOracle(), "OracleAlreadyUpToDate");
      expect(await read.rewardsBalance()).to.eq(before);
    });

    it("flips Transfer to rejected after the window closes and rewards the cranker", async () => {
      await timeTravelToUtcHour(connection, CLOSE);

      const before = await read.rewardsBalance();
      await ix.updateOracle();
      const after = await read.rewardsBalance();

      expect(await read.oracleTransferState()).to.eq("rejected");
      expect(after - before).to.eq(constants.CRANK_REWARD);
    });

    it("rejects a second crank while still closed", async () => {
      const before = await read.rewardsBalance();
      await expectAnchorError(ix.updateOracle(), "OracleAlreadyUpToDate");
      expect(await read.rewardsBalance()).to.eq(before);
      expect(await read.oracleTransferState()).to.eq("rejected");
    });

    it("re-opens the next morning, and any wallet can crank for the reward", async () => {
      await timeTravelToUtcHour(connection, OPEN);
      const stranger = Keypair.generate();
      const sig = await connection.requestAirdrop(
        stranger.publicKey,
        LAMPORTS_PER_SOL
      );
      await connection.confirmTransaction(sig, "confirmed");

      await ix.updateOracle(stranger);

      expect(await read.oracleTransferState()).to.eq("approved");
      expect(await read.rewardsBalance(stranger.publicKey)).to.eq(
        constants.CRANK_REWARD
      );
    });
  });

  describe("init_oracle outside the window", () => {
    const late = createStakingFixture();

    it("starts with Transfer rejected", async () => {
      await timeTravelToUtcHour(connection, CLOSE);
      await late.setup.collection(POINTS_PER_STAKE, FREEZE_PERIOD_DAYS);
      await late.ix.initOracle();

      expect(await late.read.oracleTransferState()).to.eq("rejected");
    });
  });
});
