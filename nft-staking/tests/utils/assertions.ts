import { expect } from "chai";

/** Assert that `promise` rejects with the given Anchor error code (e.g. "NotStaked"). */
export async function expectAnchorError(
  promise: Promise<unknown>,
  code: string
): Promise<void> {
  try {
    await promise;
  } catch (e: any) {
    const got =
      e?.error?.errorCode?.code ?? `${e}\n${(e?.logs ?? []).join("\n")}`;
    expect(got).to.include(code);
    return;
  }
  expect.fail(`expected transaction to fail with ${code}`);
}

/**
 * Assert that `promise` rejects for any reason. Use for failures raised by
 * another program (e.g. Metaplex Core rejecting a transfer), where there is no
 * Anchor error code from our program to match on.
 */
export async function expectTxFailure(
  promise: Promise<unknown>
): Promise<void> {
  try {
    await promise;
  } catch {
    return;
  }
  expect.fail("expected transaction to fail");
}
