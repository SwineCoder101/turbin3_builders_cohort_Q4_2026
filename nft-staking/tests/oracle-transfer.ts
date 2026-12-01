import { expect } from "chai";
import { Keypair } from "@solana/web3.js";
import {
  createStakingFixture,
  expectAnchorError,
  expectTxFailure,
  timeTravelToUtcHour,
} from "./utils";

const POINTS_PER_STAKE = 10_000_000;
const FREEZE_PERIOD_DAYS = 7;

describe.skip("Task 2: Oracle plugin (time-based transfers)", () => {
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

  describe("setup", () => {
    it("init_oracle sets Transfer from the current window", async () => {
      await ix.initOracle();
      expect(await read.oracleTransferState()).to.eq("approved");
    });

    it("add_oracle_plugin attaches the oracle to the collection", async () => {
      await ix.addOraclePlugin();

      const oracles = await read.collectionOracles();
      expect(oracles).to.have.length(1);
      expect(oracles[0].baseAddress.toString()).to.eq(
        accounts.oracle.toBase58()
      );
    });
  });

  describe("inside the window", () => {
    it("allows transfers", async () => {
      await ix.transferNft(recipient, nft);
      expect((await read.owner(nft)).toBase58()).to.eq(recipient.toBase58());
    });

    it("update_oracle rejects cranks that don't change the state", async () => {
      await expectAnchorError(ix.updateOracle(), "OracleAlreadyUpToDate");
    });
  });

  describe("outside the window", () => {
    let blocked: Keypair;

    before(async () => {
      blocked = await setup.newNft();
      await timeTravelToUtcHour(connection, CLOSE);
    });

    it("update_oracle flips Transfer to Rejected and rewards the cranker", async () => {
      const before = await read.rewardsBalance();
      await ix.updateOracle();
      const after = await read.rewardsBalance();

      expect(await read.oracleTransferState()).to.eq("rejected");
      expect(after - before).to.eq(constants.CRANK_REWARD);
    });

    it("blocks transfers", async () => {
      await expectTxFailure(ix.transferNft(recipient, blocked));
      expect((await read.owner(blocked)).toBase58()).to.eq(user.toBase58());
    });

    it("re-opens the next morning", async () => {
      await timeTravelToUtcHour(connection, OPEN);
      await ix.updateOracle();
      expect(await read.oracleTransferState()).to.eq("approved");

      await ix.transferNft(recipient, blocked);
      expect((await read.owner(blocked)).toBase58()).to.eq(
        recipient.toBase58()
      );
    });
  });
});
