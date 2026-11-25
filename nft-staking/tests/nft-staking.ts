import { expect } from "chai";
import {
  createStakingFixture,
  expectAnchorError,
  onChainDaysSince,
  timeTravelDays,
} from "./utils";

const POINTS_PER_STAKE = 10_000_000; // 10 tokens/day (6 decimals)
const FREEZE_PERIOD_DAYS = 7;
const TIME_TRAVEL_DAYS = 8;

describe("nft-staking", () => {
  const { connection, user, accounts, ix, read } = createStakingFixture();

  describe("setup", () => {
    it("creates a collection owned by the program PDA", async () => {
      await ix.createCollection();

      const collection = await read.collection();
      expect(collection.updateAuthority.toString()).to.eq(
        accounts.updateAuthority.toBase58()
      );
    });

    it("mints an NFT into the collection", async () => {
      await ix.mintNft();

      const nft = await read.nft();
      expect(nft.owner.toString()).to.eq(user.toBase58());
      expect(nft.updateAuthority.type).to.eq("Collection");
      expect(nft.updateAuthority.address?.toString()).to.eq(
        accounts.collection.publicKey.toBase58()
      );
    });

    it("initializes the staking config and rewards mint", async () => {
      await ix.initConfig(POINTS_PER_STAKE, FREEZE_PERIOD_DAYS);

      const config = await read.config();
      expect(config.pointsPerStake).to.eq(POINTS_PER_STAKE);
      expect(config.freezePeriod).to.eq(FREEZE_PERIOD_DAYS);

      const mint = await read.rewardsMint();
      expect(mint.decimals).to.eq(6);
      expect(mint.mintAuthority?.toBase58()).to.eq(accounts.config.toBase58());
    });
  });

  describe("stake", () => {
    it("marks the NFT as staked and freezes it", async () => {
      await ix.stake();

      expect(await read.attribute("staked")).to.eq("true");
      expect(Number(await read.attribute("staked_at"))).to.be.greaterThan(0);
      expect(await read.isFrozen()).to.eq(true);
    });

    it("rejects staking an already staked NFT", async () => {
      await expectAnchorError(ix.stake(), "AlreadyStaked");
    });
  });

  describe("unstake", () => {
    it("rejects unstaking before the freeze period elapses", async () => {
      await expectAnchorError(ix.unstake(), "FreezePeriodNotElapsed");
    });

    it("unstakes after the freeze period, thaws the NFT and mints rewards", async () => {
      const stakedAt = Number(await read.attribute("staked_at"));
      await timeTravelDays(connection, TIME_TRAVEL_DAYS);

      const before = await read.rewardsBalance();
      await ix.unstake();
      const after = await read.rewardsBalance();

      const daysStaked = await onChainDaysSince(connection, stakedAt);
      expect(daysStaked).to.be.gte(TIME_TRAVEL_DAYS);
      expect(after - before).to.eq(BigInt(daysStaked * POINTS_PER_STAKE));

      expect(await read.attribute("staked")).to.eq("false");
      expect(await read.attribute("staked_at")).to.eq("0");
      expect(await read.isFrozen()).to.eq(false);
    });

    it("rejects unstaking an NFT that is not staked", async () => {
      await expectAnchorError(ix.unstake(), "NotStaked");
    });
  });

  describe("re-stake", () => {
    it("can stake the same NFT again and the freeze period restarts", async () => {
      await ix.stake();

      expect(await read.attribute("staked")).to.eq("true");
      expect(await read.isFrozen()).to.eq(true);
      await expectAnchorError(ix.unstake(), "FreezePeriodNotElapsed");
    });
  });
});
