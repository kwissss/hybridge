// Writes the totals that the tests of the networth expect, with the unchanged library on Node.js.
// Usage: node scripts/networth-totals.cjs <node_modules with skyhelper-networth>
const fs = require("node:fs");
const path = require("node:path");

const library = path.resolve(process.argv[2], "skyhelper-networth");
const fixtures = path.join(__dirname, "../src/bridge/tests/fixtures/networth");
const read = (name) => JSON.parse(fs.readFileSync(path.join(fixtures, name), "utf8"));

// The library fetches the item list when it loads, and gets the recorded one here.
const axios = require.resolve("axios", { paths: [library] });
const fetched = { get: async () => ({ data: read("items.json") }), isAxiosError: () => false };
require.cache[axios] = { id: axios, filename: axios, loaded: true, exports: fetched };
const { ProfileNetworthCalculator } = require(library);

async function main() {
  const prices = read("prices.json");
  // Each number comes from a calculator of its own, so neither can change the other.
  const total = async (...player) => {
    const calculator = () => new ProfileNetworthCalculator(...player);
    return {
      total: (await calculator().getNetworth({ prices })).networth,
      withoutCosmetics: (await calculator().getNonCosmeticNetworth({ prices })).networth,
    };
  };
  const [profile] = read("profiles.json").profiles;
  const [[player, member]] = Object.entries(profile.members);
  const museum = read("museum.json").members[player];
  const { balance } = profile.banking;
  const totals = {
    profile: await total(member, museum, balance),
    "profile without museum": await total(member, undefined, balance),
  };
  for (const [name, only] of Object.entries(read("cases.json"))) {
    totals[name] = await total(only, undefined, 0);
  }
  fs.writeFileSync(path.join(fixtures, "totals.json"), `${JSON.stringify(totals, null, 2)}\n`);
  // A timer of the library keeps Node.js running.
  process.exit();
}

main();
