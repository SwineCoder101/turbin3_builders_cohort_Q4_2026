import { expect } from "chai";
import { Keypair, LAMPORTS_PER_SOL } from "@solana/web3.js";
import { CheckResult } from "@metaplex-foundation/mpl-core";
import {
  createStakingFixture,
  expectTxFailure,
  timeTravelToUtcHour,
} from "./utils";

const POINTS_PER_STAKE = 10_000_000;
const FREEZE_PERIOD_DAYS = 7;

// init_oracle / update_oracle on their own are covered in oracle-crank.ts;
// here they are only used as setup steps.
describe("Task 2: Oracle plugin (time-based transfers)", () => {
  const { connection, constants, accounts, user, ix, setup, read } =
    createStakingFixture();
  const { TRANSFER_WINDOW_START_HOUR: OPEN, TRANSFER_WINDOW_END_HOUR: CLOSE } =
    constants;
  const recipient = Keypair.generate().publicKey;

  let nft: Keypair;

  before(async () => {
    await setup.collection(POINTS_PER_STAKE, FREEZE_PERIOD_DAYS);
    nft = await setup.newNft();
    await timeTravelToUtcHour(connection, OPEN);
  });

  describe("add_oracle_plugin", () => {
    it("fails before the oracle is initialised", async () => {
      await expectTxFailure(ix.addOraclePlugin());
      expect(await read.collectionOracles()).to.have.length(0);
    });

    it("attaches the oracle to the collection, checking transfers only", async () => {
      await ix.initOracle();
      await ix.addOraclePlugin();

      const oracles = await read.collectionOracles();
      expect(oracles).to.have.length(1);
      expect(oracles[0].baseAddress.toString()).to.eq(
        accounts.oracle.toBase58()
      );
      expect(oracles[0].lifecycleChecks).to.deep.eq({
        transfer: [CheckResult.CAN_REJECT],
      });
      expect(oracles[0].resultsOffset).to.deep.eq({ type: "Anchor" });
    });

    it("cannot attach the same oracle twice", async () => {
      await expectTxFailure(ix.addOraclePlugin());
      expect(await read.collectionOracles()).to.have.length(1);
    });
  });

  describe("inside the window", () => {
    it("allows transfers", async () => {
      await ix.transferNft(recipient, nft);
      expect((await read.owner(nft)).toBase58()).to.eq(recipient.toBase58());
    });

    it("rejects a transfer by someone who doesn't own the NFT", async () => {
      const victim = await setup.newNft();
      const stranger = Keypair.generate();
      const sig = await connection.requestAirdrop(
        stranger.publicKey,
        LAMPORTS_PER_SOL
      );
      await connection.confirmTransaction(sig, "confirmed");

      await expectTxFailure(
        ix.transferNft(stranger.publicKey, victim, stranger)
      );
      expect((await read.owner(victim)).toBase58()).to.eq(user.toBase58());
    });

    it("still blocks transfers of a staked (frozen) NFT", async () => {
      const staked = await setup.stakedNft();

      await expectTxFailure(ix.transferNft(recipient, staked));
      expect((await read.owner(staked)).toBase58()).to.eq(user.toBase58());
    });
  });

  describe("outside the window", () => {
    let blocked: Keypair;

    before(async () => {
      blocked = await setup.newNft();
      await timeTravelToUtcHour(connection, CLOSE);
      await ix.updateOracle();
      expect(await read.oracleTransferState()).to.eq("rejected");
    });

    it("blocks transfers", async () => {
      await expectTxFailure(ix.transferNft(recipient, blocked));
      expect((await read.owner(blocked)).toBase58()).to.eq(user.toBase58());
    });

    it("re-opens the next morning after a crank", async () => {
      await timeTravelToUtcHour(connection, OPEN);
      await ix.updateOracle();

      await ix.transferNft(recipient, blocked);
      expect((await read.owner(blocked)).toBase58()).to.eq(
        recipient.toBase58()
      );
    });
  });
});
