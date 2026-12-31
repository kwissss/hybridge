// Runs the unchanged files of skyhelper-networth without Node.js. `files` holds each of them as a
// function, `decode` turns base64 text or an array of bytes into the NBT data in it, and `answer` is
// Hypixel's answer with the list of all items.
(files, decode, answer) => {
  const decoded = (data) => (data?.length ? decode(data) : {});
  const itemsIn = (data) => decoded(data).i ?? [];
  const constant = (value) => () => value;
  const modules = {
    fs: { existsSync: constant(false), writeFileSync() {} },
    path: { join: (...parts) => parts.join("/") },
    // The three files of the library that need Node.js or the network, with the same functions.
    "helper/decode.js": {
      decodeNbtData: async (data) => decoded(data),
      decodeItem: async (data) => itemsIn(data),
      decodeItems: async (list) => list.flat().map(itemsIn),
      decodeItemsObject: async (lists) =>
        Object.fromEntries(Object.entries(lists).map(([key, data]) => [key, itemsIn(data)])),
    },
    "helper/prices.js": {
      async getPrices() {
        throw new Error("the prices are missing");
      },
    },
    "managers/NetworthManager.js": {
      itemsPromise: Promise.resolve(),
      getCachePrices: constant(true),
      getPricesRetries: constant(1),
      getCachePricesTime: constant(0),
      getIncludeItemData: constant(false),
    },
  };
  // The byte array of a cake bag goes to `decode` as it is.
  globalThis.Buffer = { from: (bytes) => bytes };
  // The library writes a backup of the item list when the last one is old. At this time none is,
  // which saves the memory of the text.
  Date.now = constant(0);

  const path = (from, name) => {
    if (!name.startsWith(".")) return name;
    const parts = from.split("/").slice(0, -1);
    for (const part of name.split("/")) {
      if (part === "..") parts.pop();
      else if (part !== ".") parts.push(part);
    }
    const file = parts.join("/");
    return file.endsWith(".js") ? file : `${file}.js`;
  };
  const load = (name) => {
    if (!(name in modules)) {
      if (!(name in files)) throw new Error(`no module ${name}`);
      const module = { exports: {} };
      modules[name] = module.exports;
      files[name](module, module.exports, (other) => load(path(name, other)), "");
      modules[name] = module.exports;
    }
    return modules[name];
  };

  load("constants/itemsMap.js").setItems(answer.items);
  const Calculator = load("calculators/ProfileNetworthCalculator.js");
  // One calculator gives both numbers, because it decodes the items only once.
  return (member, museum, bank, prices) => {
    const calculator = new Calculator(member, museum, bank);
    const options = { prices, onlyNetworth: true, sortItems: false, stackItems: true };
    return async (method) => (await calculator[method](options)).networth;
  };
};
