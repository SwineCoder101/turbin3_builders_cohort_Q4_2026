import { expect } from "chai";
import {
  createStakingFixture,
  expectAnchorError,
  onChainDaysSince,
  timeTravelDays,
} from "./utils";

const POINTS_PER_STAKE = 10_000_000;
const FREEZE_PERIOD_DAYS = 7;

describe.skip("Task 1.2: burn_staked_nft", () => {
  const { connection, constants, ix, setup, read } = createStakingFixture();

  before(async () => {
    await setup.collection(POINTS_PER_STAKE, FREEZE_PERIOD_DAYS);
  });

  it("rejects burning an NFT that is not staked", async () => {
    const unstaked = await setup.newNft();

    await expectAnchorError(ix.burnStakedNft(unstaked), "NotStaked");
    expect(await read.nftExists(unstaked)).to.eq(true);
  });

  it("burns a staked NFT and mints accrued rewards plus the bonus", async () => {
    const nft = await setup.stakedNft();
    const stakedAt = Number(await read.attribute("staked_at", nft));
    await timeTravelDays(connection, 2);

    const before = await read.rewardsBalance();
    await ix.burnStakedNft(nft);
    const after = await read.rewardsBalance();

    const days = await onChainDaysSince(connection, stakedAt);
    expect(after - before).to.eq(
      BigInt(days * POINTS_PER_STAKE) + constants.BURN_BONUS
    );
    expect(await read.nftExists(nft)).to.eq(false);
  });

  it("can burn during the freeze period (no waiting required)", async () => {
    const nft = await setup.stakedNft();

    const before = await read.rewardsBalance();
    await ix.burnStakedNft(nft);
    const after = await read.rewardsBalance();

    expect(after - before).to.eq(constants.BURN_BONUS);
    expect(await read.nftExists(nft)).to.eq(false);
  });
});
