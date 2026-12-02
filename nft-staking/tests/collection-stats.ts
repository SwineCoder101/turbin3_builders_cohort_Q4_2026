import { expect } from "chai";
import { Keypair } from "@solana/web3.js";
import {
  createStakingFixture,
  expectAnchorError,
  timeTravelDays,
} from "./utils";

const POINTS_PER_STAKE = 10_000_000;
const FREEZE_PERIOD_DAYS = 7;

describe("Task 1.3: collection total_staked attribute", () => {
  const { connection, constants, ix, setup, read } = createStakingFixture();
  const totalStaked = () =>
    read.collectionAttribute(constants.TOTAL_STAKED_KEY);

  let first: Keypair;
  let second: Keypair;

  before(async () => {
    await setup.collection(POINTS_PER_STAKE, FREEZE_PERIOD_DAYS);
    first = await setup.newNft();
    second = await setup.newNft();
  });

  it("starts without a total_staked attribute", async () => {
    expect(await totalStaked()).to.be.undefined;
  });

  it("increments on stake", async () => {
    await ix.stake(first);
    expect(await totalStaked()).to.eq("1");

    await ix.stake(second);
    expect(await totalStaked()).to.eq("2");
  });

  it("decrements on unstake", async () => {
    await timeTravelDays(connection, FREEZE_PERIOD_DAYS + 1);
    await ix.unstake(first);
    expect(await totalStaked()).to.eq("1");
  });

  it("decrements on burn", async () => {
    await ix.burnStakedNft(second);
    expect(await totalStaked()).to.eq("0");
  });

  it("increments again on re-stake", async () => {
    await ix.stake(first);
    expect(await totalStaked()).to.eq("1");
  });

  it("does not change when a stake is rejected", async () => {
    await expectAnchorError(ix.stake(first), "AlreadyStaked");
    expect(await totalStaked()).to.eq("1");
  });
});
