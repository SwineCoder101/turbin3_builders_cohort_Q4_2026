import { expect } from "chai";
import { Keypair } from "@solana/web3.js";
import {
  createStakingFixture,
  expectAnchorError,
  onChainDaysSince,
  timeTravelDays,
} from "./utils";

const POINTS_PER_STAKE = 10_000_000;
const FREEZE_PERIOD_DAYS = 7;

describe("Task 1.1: claim_rewards", () => {
  const { connection, constants, ix, setup, read } = createStakingFixture();
  let nft: Keypair;

  before(async () => {
    await setup.collection(POINTS_PER_STAKE, FREEZE_PERIOD_DAYS);
    nft = await setup.stakedNft();
  });

  it("rejects claiming before a full day has passed", async () => {
    await expectAnchorError(ix.claimRewards(nft), "NothingToClaim");
  });

  it("mints accrued rewards and keeps the NFT staked and frozen", async () => {
    const stakedAt = Number(await read.attribute("staked_at", nft));
    await timeTravelDays(connection, 3);

    const before = await read.rewardsBalance();
    await ix.claimRewards(nft);
    const after = await read.rewardsBalance();

    const days = await onChainDaysSince(connection, stakedAt);
    expect(after - before).to.eq(BigInt(days * POINTS_PER_STAKE));

    expect(await read.attribute("staked", nft)).to.eq("true");
    expect(await read.isFrozen(nft)).to.eq(true);
    expect(
      Number(await read.attribute(constants.LAST_CLAIMED_AT_KEY, nft))
    ).to.be.greaterThan(stakedAt);
  });

  it("does not pay the same days twice", async () => {
    await expectAnchorError(ix.claimRewards(nft), "NothingToClaim");
  });

  it("unstake only pays rewards accrued since the last claim", async () => {
    const lastClaimedAt = Number(
      await read.attribute(constants.LAST_CLAIMED_AT_KEY, nft)
    );
    await timeTravelDays(connection, FREEZE_PERIOD_DAYS);

    const before = await read.rewardsBalance();
    await ix.unstake(nft);
    const after = await read.rewardsBalance();

    const days = await onChainDaysSince(connection, lastClaimedAt);
    expect(after - before).to.eq(BigInt(days * POINTS_PER_STAKE));
  });

  it("rejects claiming for an NFT that is not staked", async () => {
    await expectAnchorError(ix.claimRewards(nft), "NotStaked");
  });
});
