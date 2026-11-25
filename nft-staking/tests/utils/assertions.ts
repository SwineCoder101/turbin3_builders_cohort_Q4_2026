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
