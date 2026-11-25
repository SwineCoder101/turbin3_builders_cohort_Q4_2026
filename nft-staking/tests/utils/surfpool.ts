import { Connection, SYSVAR_CLOCK_PUBKEY } from "@solana/web3.js";

export const SECONDS_PER_DAY = 86_400;

/** On-chain `Clock.unix_timestamp` (what the program sees), in seconds. */
export async function onChainNow(connection: Connection): Promise<number> {
  const info = await connection.getAccountInfo(SYSVAR_CLOCK_PUBKEY);
  if (!info) throw new Error("Clock sysvar not found");
  // Clock layout: slot u64 | epoch_start_timestamp i64 | epoch u64 | leader_schedule_epoch u64 | unix_timestamp i64
  return Number(info.data.readBigInt64LE(32));
}

/** Whole days elapsed on-chain since `sinceUnixSecs`. */
export async function onChainDaysSince(
  connection: Connection,
  sinceUnixSecs: number
): Promise<number> {
  return Math.floor(
    ((await onChainNow(connection)) - sinceUnixSecs) / SECONDS_PER_DAY
  );
}

/**
 * Surfpool-only RPC: move the validator clock forward by `days`,
 * relative to the current on-chain clock (Surfpool keeps state between runs,
 * so wall-clock time is not a reliable base).
 */
export async function timeTravelDays(
  connection: Connection,
  days: number
): Promise<void> {
  const target = (await onChainNow(connection)) + days * SECONDS_PER_DAY;
  await surfnetRpc(connection, "surfnet_timeTravel", [
    { absoluteTimestamp: target * 1000 },
  ]);
  // Give Surfpool a moment to produce a block with the new clock.
  await sleep(1000);
}

async function surfnetRpc(
  connection: Connection,
  method: string,
  params: unknown[]
): Promise<unknown> {
  const res = await fetch(connection.rpcEndpoint, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  const json = (await res.json()) as { result?: unknown; error?: unknown };
  if (json.error) {
    throw new Error(
      `${method} failed (is surfpool running?): ${JSON.stringify(json.error)}`
    );
  }
  return json.result;
}

export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
