# Changelog

## [0.4.1](https://github.com/kwissss/hybridge/compare/0.4.0...0.4.1) (2027-01-02)


### Features

* **alerts:** ping a role when somebody must act ([#738](https://github.com/kwissss/hybridge/issues/738)) ([06fe9af](https://github.com/kwissss/hybridge/commit/06fe9af6ad50ecb4a6bd7555d7d8479af51e2ee5))
* **alerts:** post each error of an outage once and count the failed tries ([#741](https://github.com/kwissss/hybridge/issues/741)) ([17d27cf](https://github.com/kwissss/hybridge/commit/17d27cf9f320fa5f299a3c492b530cf7e923f6ab))
* **alerts:** tell the log channel about a new release ([#739](https://github.com/kwissss/hybridge/issues/739)) ([456367d](https://github.com/kwissss/hybridge/commit/456367de5be6e3eb29725ee36298940bdbacc5db))
* **calc:** read a number with t as trillions ([a1690f6](https://github.com/kwissss/hybridge/commit/a1690f6c09d1eb03214edc7c784c89eb908cfeb5))
* **commands:** add !fairysouls, which counts a player's Fairy Souls ([a1690f6](https://github.com/kwissss/hybridge/commit/a1690f6c09d1eb03214edc7c784c89eb908cfeb5))
* **commands:** add !sb, !gexp, and !pb ([#715](https://github.com/kwissss/hybridge/issues/715)) ([d6d52c1](https://github.com/kwissss/hybridge/commit/d6d52c142ec672721f7e9d73a332b879bed8426a))
* **commands:** add boo, the Halloween version of boop ([a1690f6](https://github.com/kwissss/hybridge/commit/a1690f6c09d1eb03214edc7c784c89eb908cfeb5))
* **commands:** check a player against the guild's minimums with /requirements ([#736](https://github.com/kwissss/hybridge/issues/736)) ([524a6a9](https://github.com/kwissss/hybridge/commit/524a6a93b0a74551decf57384b84924a4e61b055))
* **commands:** leave Discord accounts out of the online list ([#768](https://github.com/kwissss/hybridge/issues/768)) ([b297dce](https://github.com/kwissss/hybridge/commit/b297dce7065592071a7c526acb7d0ffb70533367))
* **commands:** show Catacombs progress, the reached bestiary milestone, and networth without cosmetics ([#714](https://github.com/kwissss/hybridge/issues/714)) ([d0dbbe8](https://github.com/kwissss/hybridge/commit/d0dbbe8a63ecd3a568102093ee494152196253ff))
* **commands:** show the gain of up to 7 days in ten stat commands ([#658](https://github.com/kwissss/hybridge/issues/658)) ([bbdcea1](https://github.com/kwissss/hybridge/commit/bbdcea142ce4f28dd185c7d55d150451fcc64a48))
* **commands:** show the gain of up to 7 days in the other stat commands ([#659](https://github.com/kwissss/hybridge/issues/659)) ([19e891e](https://github.com/kwissss/hybridge/commit/19e891e5132f54116b0959c535126d1e18c8274e))
* **commands:** take slayer nicknames and a floor after !catacombs ([a1690f6](https://github.com/kwissss/hybridge/commit/a1690f6c09d1eb03214edc7c784c89eb908cfeb5))
* **competitions:** show heads in the standings, and the dates as facts ([#816](https://github.com/kwissss/hybridge/issues/816)) ([9f63d31](https://github.com/kwissss/hybridge/commit/9f63d31535e474f84075ebb6cc455f4a5fcb751c))
* **guild-chat:** show both heads and plain sentences in guild notifications ([#822](https://github.com/kwissss/hybridge/issues/822)) ([87acd53](https://github.com/kwissss/hybridge/commit/87acd533f348543142f31305ba97447bbc7d2c22))
* **guild-chat:** show both heads in mute notifications and the head in name changes ([#815](https://github.com/kwissss/hybridge/issues/815)) ([cca4b56](https://github.com/kwissss/hybridge/commit/cca4b562216818ee2d53e9da6e98d9acd9c0f943))
* **news:** post new SkyBlock patch notes ([#808](https://github.com/kwissss/hybridge/issues/808)) ([8ce9b28](https://github.com/kwissss/hybridge/commit/8ce9b28a0c558723090f72edc2138ea797f04dc0))
* **news:** shorten the posts about Hypixel's status, versions, and festivals ([#818](https://github.com/kwissss/hybridge/issues/818)) ([254e1e5](https://github.com/kwissss/hybridge/commit/254e1e5d2914b0769d558f4f61191ea33ec19884))
* **news:** show the heads of the mayors in the posts and answers about elections ([#823](https://github.com/kwissss/hybridge/issues/823)) ([2279901](https://github.com/kwissss/hybridge/commit/2279901df2d6e93ffdb15ee842f3638c6b601609))
* **purge:** list members whom the bridge has never seen ([#743](https://github.com/kwissss/hybridge/issues/743)) ([04156eb](https://github.com/kwissss/hybridge/commit/04156ebedc4ed87c30ea362b42aaed20a4bce35a))
* **reconnect:** let /reconnect end the wait for the next try ([#733](https://github.com/kwissss/hybridge/issues/733)) ([2fa42ee](https://github.com/kwissss/hybridge/commit/2fa42ee3d5e02f49e603bd3f2092cd851f2c1cf3))
* **relay:** keep deleted Discord messages out of the game ([#735](https://github.com/kwissss/hybridge/issues/735)) ([1c8482e](https://github.com/kwissss/hybridge/commit/1c8482e85948ba6b193320dec4cd4f81ba5669c5))
* **relay:** let only linked members write in the game ([#732](https://github.com/kwissss/hybridge/issues/732)) ([77bd57c](https://github.com/kwissss/hybridge/commit/77bd57c4a79bf857c598f7882d9e2411cc6c4403))
* **relay:** say why Hypixel refused a message ([#734](https://github.com/kwissss/hybridge/issues/734)) ([8fd273c](https://github.com/kwissss/hybridge/commit/8fd273c3e1ae365d1764f92e0d81dfa24c109ea4))
* **relay:** show linked members by their Minecraft name in the game ([#731](https://github.com/kwissss/hybridge/issues/731)) ([83c6ffa](https://github.com/kwissss/hybridge/commit/83c6ffacea0d2d654caba50e9db350b674e7b685))
* **status:** give the reconnect post an icon and shorten the update post ([#820](https://github.com/kwissss/hybridge/issues/820)) ([ac0db1f](https://github.com/kwissss/hybridge/commit/ac0db1f0a2ed52e37578dc52e421395e38936b98))
* **store:** keep a history of the players that somebody looked up ([#652](https://github.com/kwissss/hybridge/issues/652)) ([f2a919d](https://github.com/kwissss/hybridge/commit/f2a919df1a5fb0dfd8205959a54a452a12cc4f4a))
* **telemetry:** name the command in the trace of its event ([#814](https://github.com/kwissss/hybridge/issues/814)) ([ee4031b](https://github.com/kwissss/hybridge/commit/ee4031b50954e1ff8c0b370efca025cf8e01f74e))


### Bug Fixes

* **api:** bound the memory of a parsed answer ([#729](https://github.com/kwissss/hybridge/issues/729)) ([337a27b](https://github.com/kwissss/hybridge/commit/337a27b808b6f56c4e0714c52ea525f58378320a))
* **auto-ranks:** run again after a restart during the daily run ([#807](https://github.com/kwissss/hybridge/issues/807)) ([ef64e02](https://github.com/kwissss/hybridge/commit/ef64e02341e6b37a35a6829ead1f2faa8364cb39))
* **commands:** keep the end of !nextrank for a member who meets no condition ([#726](https://github.com/kwissss/hybridge/issues/726)) ([179100c](https://github.com/kwissss/hybridge/commit/179100c2539766837cbabe5a33c2c2826bfcfaa4))
* **connection:** give up on a login to Hypixel that gets no answer ([9178070](https://github.com/kwissss/hybridge/commit/9178070a3b78e2dc4f30aba77195a299dc4eb4d7))
* **connection:** post an alert when the address of Hypixel can't be looked up ([9178070](https://github.com/kwissss/hybridge/commit/9178070a3b78e2dc4f30aba77195a299dc4eb4d7))
* **connection:** start the silence watch only once the bridge is in the game ([#821](https://github.com/kwissss/hybridge/issues/821)) ([4a288e2](https://github.com/kwissss/hybridge/commit/4a288e2f308a02df87647462e4e3d4073d1758b1))
* **deps:** update azalea and the nightly toolchain ([#755](https://github.com/kwissss/hybridge/issues/755)) ([47f72c9](https://github.com/kwissss/hybridge/commit/47f72c9157930b32f16d9f883b4a35b6f47c5ce5))
* **deps:** update rust crate zstd to 0.14.0 ([#746](https://github.com/kwissss/hybridge/issues/746)) ([c277cd7](https://github.com/kwissss/hybridge/commit/c277cd755659bfb547ab0b7cb57dd80eceffefbb))
* **discord:** send over a new connection after a request timed out ([#813](https://github.com/kwissss/hybridge/issues/813)) ([8db8aa3](https://github.com/kwissss/hybridge/commit/8db8aa3bf51fd3e1aba98d75176f8d4c41815f75))
* **logout:** remove a saved login that no longer works ([#724](https://github.com/kwissss/hybridge/issues/724)) ([fe8d3ec](https://github.com/kwissss/hybridge/commit/fe8d3ecdb8cf3a5a5b81644427269cb071593879))
* **lookups:** limit the reads of a player whom the Guild key refuses as outside the guild ([#737](https://github.com/kwissss/hybridge/issues/737)) ([8d7e69b](https://github.com/kwissss/hybridge/commit/8d7e69b70ecc5224e01998d51a9c671c4abc6b94))
* **members:** do not call a renamed member an outsider at a sign-up or in the link review ([#727](https://github.com/kwissss/hybridge/issues/727)) ([736aa24](https://github.com/kwissss/hybridge/commit/736aa24ab94f3bd5396b0d1b1dbfc17f9d98c7d1))
* **purge:** take back a kick that still waits when its member logs in ([#725](https://github.com/kwissss/hybridge/issues/725)) ([9f2f9e6](https://github.com/kwissss/hybridge/commit/9f2f9e6ed1689345222ec9af3148e15dc8fd582e))
* **relay:** keep old Discord messages out of the game after a lost gateway connection ([#817](https://github.com/kwissss/hybridge/issues/817)) ([5459a5b](https://github.com/kwissss/hybridge/commit/5459a5be127384b70edcad9d5958416422d022da))
* **texts:** write Coleweight with a capital C ([#806](https://github.com/kwissss/hybridge/issues/806)) ([2a63c43](https://github.com/kwissss/hybridge/commit/2a63c4391951f702e487fc04d734c31dfb6ed444))


### Performance Improvements

* **role-sync:** read the linked members with one request to the gateway ([#824](https://github.com/kwissss/hybridge/issues/824)) ([ffc1ce5](https://github.com/kwissss/hybridge/commit/ffc1ce55cfe0bc9f185657522cd6761be98ee482))

## [0.4.0](https://github.com/kwissss/hybridge/compare/0.3.0...0.4.0) (2026-12-31)


### ⚠ BREAKING CHANGES

* **commands:** show the Chocolate Factory with !cf ([#670](https://github.com/kwissss/hybridge/issues/670))

### Features

* **alerts:** tell the admins when the bridge account becomes Guild Master ([#642](https://github.com/kwissss/hybridge/issues/642)) ([8d0dbab](https://github.com/kwissss/hybridge/commit/8d0dbabe99727541139850be226f75fbd948c08c))
* **chips:** add play money, dailies, and bets ([#579](https://github.com/kwissss/hybridge/issues/579)) ([677278a](https://github.com/kwissss/hybridge/commit/677278ae53db1355cdf719636a44027b253f0a0c))
* **commands:** add a calculator ([#634](https://github.com/kwissss/hybridge/issues/634)) ([b7df9c6](https://github.com/kwissss/hybridge/commit/b7df9c61f109604b8be55372cd7c5857a09e873c))
* **commands:** answer with older data while the Hypixel API is down ([#644](https://github.com/kwissss/hybridge/issues/644)) ([58cb91d](https://github.com/kwissss/hybridge/commit/58cb91d24b6db1f6f8816ea3ea3ecd54085c2584))
* **commands:** let `me` stand for the member who asks, in the stat commands ([#620](https://github.com/kwissss/hybridge/issues/620)) ([48282ee](https://github.com/kwissss/hybridge/commit/48282ee425966e85c691b0c6845aadd7b34c7af6))
* **commands:** name the player by UUID in the commands to Hypixel, and let staff type one ([#650](https://github.com/kwissss/hybridge/issues/650)) ([8c4db54](https://github.com/kwissss/hybridge/commit/8c4db54b6a7de03b66c104d178c7cdb7df7832bc))
* **commands:** show a player's Bingo points ([#649](https://github.com/kwissss/hybridge/issues/649)) ([66e194a](https://github.com/kwissss/hybridge/commit/66e194a1e4ba9bd2350c4a5ea47822a79326a1f6))
* **commands:** show a player's medals of Jacob's Farming Contests ([#635](https://github.com/kwissss/hybridge/issues/635)) ([5822ba7](https://github.com/kwissss/hybridge/commit/5822ba7dfe095a7fc43a446bf6c286e2443bef14))
* **commands:** show the Chocolate Factory with !cf ([#670](https://github.com/kwissss/hybridge/issues/670)) ([817fbbe](https://github.com/kwissss/hybridge/commit/817fbbe4d0f4f104400488ff18fa59ea1d5257b7))
* **commands:** show the perks of the leading candidates in !nextmayor ([#637](https://github.com/kwissss/hybridge/issues/637)) ([456b1cc](https://github.com/kwissss/hybridge/commit/456b1cc206846250cd8e7a651417f3520ac3422d))
* **commands:** take a tag of a linked Discord member in place of a player's name ([#633](https://github.com/kwissss/hybridge/issues/633)) ([f1f8c54](https://github.com/kwissss/hybridge/commit/f1f8c5428e0951c9a9a7c98ea0e1c67d5a1140f6))
* **commands:** take more of the names that players type ([#703](https://github.com/kwissss/hybridge/issues/703)) ([db16a2e](https://github.com/kwissss/hybridge/commit/db16a2e1e0c680293775817bb1110f668255cc91))
* **config:** set Private Message Privacy of the bridge account from /config ([#645](https://github.com/kwissss/hybridge/issues/645)) ([7388e05](https://github.com/kwissss/hybridge/commit/7388e053e96f35e97e5c05514d7d3151fc93fd18))
* **inactivity:** let officers set an inactivity notice for a member ([#713](https://github.com/kwissss/hybridge/issues/713)) ([ae278ee](https://github.com/kwissss/hybridge/commit/ae278eefee404fa595f56cdadb2247854f0d983c))


### Bug Fixes

* **api:** stop reading an answer that is too large ([#701](https://github.com/kwissss/hybridge/issues/701)) ([43bec92](https://github.com/kwissss/hybridge/commit/43bec920721483a43e5e485743b4520c6f996219))
* **auto-ranks:** demote nobody by a coleweight place that the run did not read again ([#624](https://github.com/kwissss/hybridge/issues/624)) ([d6f9614](https://github.com/kwissss/hybridge/commit/d6f96142ae80af36d2934d1251d1a1b0440a1995))
* **auto-ranks:** leave out only the member whose listed name no player has ([#625](https://github.com/kwissss/hybridge/issues/625)) ([c5bfdeb](https://github.com/kwissss/hybridge/commit/c5bfdeb531737c60630dcbbfbfe8d4e5075210c5))
* **bridge-account:** send one g toggle when guild chat is off ([#709](https://github.com/kwissss/hybridge/issues/709)) ([cfedc43](https://github.com/kwissss/hybridge/commit/cfedc434ac706c65b446b5ba1c21d00a2ecb2217))
* **cards:** escape a masked link with nested brackets in text from outside ([#656](https://github.com/kwissss/hybridge/issues/656)) ([e4e6d47](https://github.com/kwissss/hybridge/commit/e4e6d4768f1492e617ef9de4d4a28fbca39e71a9))
* **commands:** cut the card of a help category into pages with buttons ([#641](https://github.com/kwissss/hybridge/issues/641)) ([a8f989e](https://github.com/kwissss/hybridge/commit/a8f989e4e698a8174703de4da6739339d322dee4))
* **commands:** do not say that a museum is turned off or that a renamed member left ([#711](https://github.com/kwissss/hybridge/issues/711)) ([26954fa](https://github.com/kwissss/hybridge/commit/26954fa6028a01508aca4eb7e7647f391fd7a999))
* **commands:** find a pet by a part of its name, and show its name in the game ([#636](https://github.com/kwissss/hybridge/issues/636)) ([cfb0068](https://github.com/kwissss/hybridge/commit/cfb00685dcd67df0bb03215bb836541aeffccc8a))
* **commands:** keep the end of `!nextrank` when Hypixel refuses the line as a repeat ([53e89e6](https://github.com/kwissss/hybridge/commit/53e89e6bc780425a7eaa46010d90f4dd16b975cd))
* **commands:** say that `!nextrank` can't tell for a member behind an old name ([53e89e6](https://github.com/kwissss/hybridge/commit/53e89e6bc780425a7eaa46010d90f4dd16b975cd))
* **competitions:** keep the end of the !comp answers with a long competition name ([#622](https://github.com/kwissss/hybridge/issues/622)) ([44403d2](https://github.com/kwissss/hybridge/commit/44403d2d6f1ffc7c45de9242a3983ee739837b8b))
* **competitions:** keep the end of the announcement with a long competition name ([#638](https://github.com/kwissss/hybridge/issues/638)) ([20a44d0](https://github.com/kwissss/hybridge/commit/20a44d01ae1c6bd30a9326a91a8213ea2e37083f))
* **config:** accept a key that ends with a line break, and say when a key check failed ([#699](https://github.com/kwissss/hybridge/issues/699)) ([e8e3c77](https://github.com/kwissss/hybridge/commit/e8e3c770a0f82ee96e70a7a2d1eed419ccb7fcd1))
* **config:** keep a secret in a _FILE variable out of the log ([#708](https://github.com/kwissss/hybridge/issues/708)) ([7f55ab7](https://github.com/kwissss/hybridge/commit/7f55ab720bb067a0e0423e7761521e137346657b))
* **config:** show a muted bridge account and stopped reconnects in /config and /status ([#697](https://github.com/kwissss/hybridge/issues/697)) ([b07d938](https://github.com/kwissss/hybridge/commit/b07d938650babe2e559e2822bd0ff40d25f399a9))
* **deploy:** install the current release with the Compose file ([#672](https://github.com/kwissss/hybridge/issues/672)) ([c6d65e3](https://github.com/kwissss/hybridge/commit/c6d65e39a164fc765eb82571e7958dd0c94429c3))
* **join-requests:** escape the name in the audit entry of a refused Accept ([#653](https://github.com/kwissss/hybridge/issues/653)) ([55de5df](https://github.com/kwissss/hybridge/commit/55de5dfa5b5747aad1dac47f7f59c8caf7a14d7d))
* **links:** do not take another member's link with a Hypixel profile ([#694](https://github.com/kwissss/hybridge/issues/694)) ([f286f35](https://github.com/kwissss/hybridge/commit/f286f35a0ec9f1d1fbee21f6bcdd956d2b8d741a))
* **links:** keep a mute or ban on a Discord member who unlinks ([#691](https://github.com/kwissss/hybridge/issues/691)) ([c47ac07](https://github.com/kwissss/hybridge/commit/c47ac07c1008c86736fa4b0b488cd64cb69511db))
* **links:** name the Discord account after !link, and keep the cooldown of /inactivity ([#707](https://github.com/kwissss/hybridge/issues/707)) ([83a65cd](https://github.com/kwissss/hybridge/commit/83a65cdc3b23f7e9692ac7e3df65dce135adda3b))
* **login:** start a new login when the Microsoft login is no longer valid ([#695](https://github.com/kwissss/hybridge/issues/695)) ([f43238a](https://github.com/kwissss/hybridge/commit/f43238a177c59c9558b1706a6185c3279a893760))
* **lookups:** answer at once when Hypixel or Mojang limits the requests ([#702](https://github.com/kwissss/hybridge/issues/702)) ([f90ac10](https://github.com/kwissss/hybridge/commit/f90ac10bfca9a74ecd0e2bc730853a82676d46d4))
* **lookups:** let the fetch queue itself keep the pause of ninjune.dev ([#626](https://github.com/kwissss/hybridge/issues/626)) ([75a2706](https://github.com/kwissss/hybridge/commit/75a27060fc43e21b6a83c2b261832fa4c5b02b5c))
* **lookups:** show new data about a player after an hour ([#616](https://github.com/kwissss/hybridge/issues/616)) ([e40341e](https://github.com/kwissss/hybridge/commit/e40341e47a247976159780226bc1314d49b13919))
* **lookups:** wait for a minute after a failed read of a player ([#628](https://github.com/kwissss/hybridge/issues/628)) ([3487ab4](https://github.com/kwissss/hybridge/commit/3487ab4f27ab22dc0fdca2d3594d0768cb2b5d12))
* **member-list:** keep the roles and records of a renamed member while a listed name has no answer ([#647](https://github.com/kwissss/hybridge/issues/647)) ([17fa097](https://github.com/kwissss/hybridge/commit/17fa097d0fe760e91753291fb9d137cbae636192))
* **member-list:** keep the roles and records when the bridge account is in another guild ([#718](https://github.com/kwissss/hybridge/issues/718)) ([c196db4](https://github.com/kwissss/hybridge/commit/c196db4b0a22bb987f0abce76696e5969ece5788))
* **purge:** do not count the bridge's time off Hypixel, and check again before each kick ([#693](https://github.com/kwissss/hybridge/issues/693)) ([bfcecac](https://github.com/kwissss/hybridge/commit/bfcecacb0fda3ea53abd74834311f5b5a1cc2766))
* **relay:** hide links without https:// from the game, and mention members by the name they show ([#710](https://github.com/kwissss/hybridge/issues/710)) ([3329b99](https://github.com/kwissss/hybridge/commit/3329b99587678aac8092fd1cffc888a4a07a3936))
* **relay:** send polls to the game, and look up the webhook again after an error ([#706](https://github.com/kwissss/hybridge/issues/706)) ([0148b73](https://github.com/kwissss/hybridge/commit/0148b73e371a8123fa9c2dea1e1af6bcafb0cf31))
* **relay:** show the author of a message whose Discord name has only emoji ([#690](https://github.com/kwissss/hybridge/issues/690)) ([8e14c23](https://github.com/kwissss/hybridge/commit/8e14c23ca88d13584e1b63c343641513f6f2a439))
* **send-queue:** send the commands of officers ahead of waiting chat ([#696](https://github.com/kwissss/hybridge/issues/696)) ([b41709b](https://github.com/kwissss/hybridge/commit/b41709bf26410e1acf9d64c790296082f4d3be10))


### Performance Improvements

* **link-members:** search a large Discord server instead of reading all its members ([#646](https://github.com/kwissss/hybridge/issues/646)) ([9bcbf46](https://github.com/kwissss/hybridge/commit/9bcbf468db0c4c33d45120c6eb61b957b62f2ecd))

## [0.3.0](https://github.com/kwissss/hybridge/compare/0.2.1...0.3.0) (2026-12-30)


### ⚠ BREAKING CHANGES

* Hybridge no longer passes commands on to Soopy, and the settings soopy.enabled and soopy.prefix are gone. Remove HYBRIDGE__SOOPY__ENABLED and HYBRIDGE__SOOPY__PREFIX, and their _FILE forms, before the update, because the bridge does not start while one of them is set.

### Features

* **commands:** add !deaths, !fishing, !minions, and !safari ([b4db840](https://github.com/kwissss/hybridge/commit/b4db84073efff75c49eb4b3f737c34b5c067e094))
* **commands:** add !ores, !fossils, and !hotf ([b4db840](https://github.com/kwissss/hybridge/commit/b4db84073efff75c49eb4b3f737c34b5c067e094))
* **commands:** add short names for 13 commands, such as !nuc and !nr ([b4db840](https://github.com/kwissss/hybridge/commit/b4db84073efff75c49eb4b3f737c34b5c067e094))
* **commands:** count Catacombs and class levels above 50 in `!catacombs` ([23bb5d7](https://github.com/kwissss/hybridge/commit/23bb5d77a1cb0ebd6898631aaf49788e9236eb35))
* **commands:** list a player's profiles with !profiles, and take a profile name in lookups ([b4db840](https://github.com/kwissss/hybridge/commit/b4db84073efff75c49eb4b3f737c34b5c067e094))
* **commands:** roll the High Class dice with `!dice roll` ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show a guild by its name ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show a player's Accessory Power, highest damage, kills, and Diana stats ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show a player's active pet, Dojo scores, and faction ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show a player's Chocolate Factory, Scathas, shards, Huntraps, Rift progress, Tree Gifts, and dragons ([23bb5d7](https://github.com/kwissss/hybridge/commit/23bb5d77a1cb0ebd6898631aaf49788e9236eb35))
* **commands:** show a player's Garden level and visitors ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show a player's last dungeon or Kuudra run with !lastrun ([b4db840](https://github.com/kwissss/hybridge/commit/b4db84073efff75c49eb4b3f737c34b5c067e094))
* **commands:** show a player's Mines of Divan treasures in `!nucleus` ([23bb5d7](https://github.com/kwissss/hybridge/commit/23bb5d77a1cb0ebd6898631aaf49788e9236eb35))
* **commands:** show a player's museum ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show any pet of a player in `!pet`, and the harvest of a crop in `!garden` ([23bb5d7](https://github.com/kwissss/hybridge/commit/23bb5d77a1cb0ebd6898631aaf49788e9236eb35))
* **commands:** show how many commissions a player did ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show how many gifts a player gave and received ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show how much of an item a player has in their sacks ([dbabdd0](https://github.com/kwissss/hybridge/commit/dbabdd0b10aca24c711b5a946e162caf5e8eeeff))
* **commands:** show secrets per run, minion slots, the Critterdex, Whispers, ore types, and all Kuudra runs ([23bb5d7](https://github.com/kwissss/hybridge/commit/23bb5d77a1cb0ebd6898631aaf49788e9236eb35))
* **commands:** show the current Fire Sale ([55686d8](https://github.com/kwissss/hybridge/commit/55686d8ae0ec705fb66f5407e07f4c64f6076af4))
* **commands:** show the level with overflow of a skill at its highest level ([b4db840](https://github.com/kwissss/hybridge/commit/b4db84073efff75c49eb4b3f737c34b5c067e094))
* **commands:** show the mild and extreme SkyBlock weather with !weather ([b4db840](https://github.com/kwissss/hybridge/commit/b4db84073efff75c49eb4b3f737c34b5c067e094))
* **commands:** take Soopy's command names as short names ([dbabdd0](https://github.com/kwissss/hybridge/commit/dbabdd0b10aca24c711b5a946e162caf5e8eeeff))
* remove the Soopy commands ([dbabdd0](https://github.com/kwissss/hybridge/commit/dbabdd0b10aca24c711b5a946e162caf5e8eeeff))


### Bug Fixes

* **auto-ranks:** name the members whose coleweight the run couldn't check ([109c545](https://github.com/kwissss/hybridge/commit/109c54580c28dfafbe1d9faf513381a591faaa99))
* **commands:** name the treasure catches of !fishing as the game does, and add the outstanding ones ([#586](https://github.com/kwissss/hybridge/issues/586)) ([a719bfb](https://github.com/kwissss/hybridge/commit/a719bfbc115bf2ae2751f8528eabc945423434d4))
* **news:** log a failed read of Hypixel's status page as a warning only from the third in a row ([109c545](https://github.com/kwissss/hybridge/commit/109c54580c28dfafbe1d9faf513381a591faaa99))
* **send-queue:** wait 4 seconds for the game to show a line ([109c545](https://github.com/kwissss/hybridge/commit/109c54580c28dfafbe1d9faf513381a591faaa99))

## [0.2.1](https://github.com/kwissss/hybridge/compare/0.2.0...0.2.1) (2026-12-29)


### Features

* **commands:** add !powder, !hotm, !nucleus, !corpses, !forge, and !fetchur ([45e015c](https://github.com/kwissss/hybridge/commit/45e015cfcd3cd4e59f9edeb132a013e3b376862b))
* **commands:** add pages to !help and to the areas of !be ([45e015c](https://github.com/kwissss/hybridge/commit/45e015cfcd3cd4e59f9edeb132a013e3b376862b))
* **commands:** let a guild add its own 8ball answers ([#551](https://github.com/kwissss/hybridge/issues/551)) ([7c63933](https://github.com/kwissss/hybridge/commit/7c63933342ced0f1bd96f4e67cf10020c09371d9))
* **commands:** show which guild a player is in with !guildof ([45e015c](https://github.com/kwissss/hybridge/commit/45e015cfcd3cd4e59f9edeb132a013e3b376862b))
* **config:** offer the guild ranks that no member holds on Rank roles and Command permissions ([4086e8e](https://github.com/kwissss/hybridge/commit/4086e8e7e5f88d0b7acc34b6728f85718c808d58))
* **discord:** show a transfer of the Guild Master rank and read the member list after it ([d77b2bc](https://github.com/kwissss/hybridge/commit/d77b2bccbc8a42c772a29fb2c2f9396e727328b5))
* **links:** add a message with buttons to link an account and check a rank ([9ea14cd](https://github.com/kwissss/hybridge/commit/9ea14cd9fdb20cb2b8a0abb79f7d74e8ec0d1931))
* **lookups:** say when the Guild key is for another guild than the bridge account's ([4086e8e](https://github.com/kwissss/hybridge/commit/4086e8e7e5f88d0b7acc34b6728f85718c808d58))
* **minecraft:** take the chat author's UUID from the click event on the name ([#552](https://github.com/kwissss/hybridge/issues/552)) ([490d83f](https://github.com/kwissss/hybridge/commit/490d83f342bb96fa598fb3a13c1e09202a8e2e23))
* **relay:** show a voice message from Discord as one in the game ([#545](https://github.com/kwissss/hybridge/issues/545)) ([4d0a379](https://github.com/kwissss/hybridge/commit/4d0a37913e258c776814b1b7925060c0212c30c9))
* **telemetry:** log what caused each request to the Hypixel API, and who asked ([#546](https://github.com/kwissss/hybridge/issues/546)) ([7f84dca](https://github.com/kwissss/hybridge/commit/7f84dca6b7ce17518cf45bcfa57a94e1c4b69801))


### Bug Fixes

* **bridge-account:** do not take a member list from before a kick for a return to the guild ([d77b2bc](https://github.com/kwissss/hybridge/commit/d77b2bccbc8a42c772a29fb2c2f9396e727328b5))
* **competitions:** keep the result line whole in the game with a long competition name ([#532](https://github.com/kwissss/hybridge/issues/532)) ([2bb435d](https://github.com/kwissss/hybridge/commit/2bb435d52915f1a1c449d325aefdd99323b4a1f3))
* **discord:** wait after a 429 for the whole bot ([#535](https://github.com/kwissss/hybridge/issues/535)) ([8418ac4](https://github.com/kwissss/hybridge/commit/8418ac4e456329b1dec692802d73bfdb3f86fbb4))
* **links:** hold auto-link while the bridge account is outside its guild ([#533](https://github.com/kwissss/hybridge/issues/533)) ([ffaa3e2](https://github.com/kwissss/hybridge/commit/ffaa3e2afafafd8e34bbde83c96dc00e0b197364))
* **links:** limit how often a member can use /link with a player name ([9ea14cd](https://github.com/kwissss/hybridge/commit/9ea14cd9fdb20cb2b8a0abb79f7d74e8ec0d1931))
* **lookups:** pause a Hypixel key for 5 minutes after Hypixel rejects it ([4086e8e](https://github.com/kwissss/hybridge/commit/4086e8e7e5f88d0b7acc34b6728f85718c808d58))
* **relay:** show a player name with 12 or more digits without commas in the game ([#554](https://github.com/kwissss/hybridge/issues/554)) ([3bd891f](https://github.com/kwissss/hybridge/commit/3bd891fa2c5b2bc7b5aca6dabe0da9ba356cda7f))

## [0.2.0](https://github.com/kwissss/hybridge/compare/0.1.10...0.2.0) (2026-12-29)


### ⚠ BREAKING CHANGES

* **ranks:** Automatic ranks need a Hypixel key. Without one, they are off until a Guild key or an application key is set. The rules and the grace periods stay.
* **links:** link a player only when they join the guild, with Auto-link off by default, and delete the stored refusals
* **ranks:** promote with !nextrank, and give ranks by level or guild experience only there
* Auto-link is off after the update, unless HYBRIDGE__DISCORD__AUTO_LINK is true. The variable still works, and it locks the setting in /config. Without the variable, an admin turns Auto-link on on the page Role sync of /config. It needs a Hypixel key, and links a player only when they join the guild after that. Delete old backups and the files hybridge.db.v*.bak, which still hold the deleted guild experience and refused links.
* **notifications:** Guild notifications can no longer have a channel of their own. Remove HYBRIDGE__GUILD_NOTIFICATIONS__CHANNEL and HYBRIDGE__RELAY__EMBED_HEAD, and their _FILE forms, before the update, because the bridge does not start while one of them is set.

### Features

* **commands:** keep an answer of !seen for 15 minutes, and show its age ([1856ac2](https://github.com/kwissss/hybridge/commit/1856ac26dd7cbb18f0496ec0ac7f1bb3faa49126))
* **commands:** list only the names of the commands in /help ([#480](https://github.com/kwissss/hybridge/issues/480)) ([d9dd59e](https://github.com/kwissss/hybridge/commit/d9dd59eb3bb6aff92a2b9887703a03120b78f273))
* **commands:** look up a player's collection with !collection ([dfefb70](https://github.com/kwissss/hybridge/commit/dfefb70711254298779028f53b456653230ab5e6))
* **commands:** look up kills, deaths, and KDR of a bestiary family or area with !be ([dfefb70](https://github.com/kwissss/hybridge/commit/dfefb70711254298779028f53b456653230ab5e6))
* **commands:** replace the slash commands for public SkyBlock data with chat commands, such as !level ([a27e4ff](https://github.com/kwissss/hybridge/commit/a27e4ff323f028438817ce33be4e19224df61098))
* **commands:** say with each dice win how long it took, or that it came back-to-back ([#483](https://github.com/kwissss/hybridge/issues/483)) ([3d6454e](https://github.com/kwissss/hybridge/commit/3d6454eb9f79e446a5ca1ddae676c6ddcf070d9a))
* **commands:** show if a player is online or when they last were with !seen ([dfefb70](https://github.com/kwissss/hybridge/commit/dfefb70711254298779028f53b456653230ab5e6))
* **commands:** show live times and line breaks in the answers of the bridge channel ([dfefb70](https://github.com/kwissss/hybridge/commit/dfefb70711254298779028f53b456653230ab5e6))
* **commands:** show the networth of a player ([26e4967](https://github.com/kwissss/hybridge/commit/26e49674350764b88bb8e6e092ab26cc73ae99d5))
* **commands:** show the next SkyBlock events with !events ([dfefb70](https://github.com/kwissss/hybridge/commit/dfefb70711254298779028f53b456653230ab5e6))
* **commands:** show who leads the election and the next special mayor with !nextmayor ([dfefb70](https://github.com/kwissss/hybridge/commit/dfefb70711254298779028f53b456653230ab5e6))
* **config:** make single Discord users admins with a variable ([#486](https://github.com/kwissss/hybridge/issues/486)) ([1b0da89](https://github.com/kwissss/hybridge/commit/1b0da899ff59ec5e36de8566a3f9425591cf10b3))
* follow the Hypixel API policy of 2026-12-28 ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **guild:** tell the guild when a member has a new name ([6b85007](https://github.com/kwissss/hybridge/commit/6b85007a884aa1ff4a6b68bbd0610b780e9363a9))
* **links:** link a new guild member from their Hypixel profile, with one read at the join and off by default ([1856ac2](https://github.com/kwissss/hybridge/commit/1856ac26dd7cbb18f0496ec0ac7f1bb3faa49126))
* **links:** link a player only when they join the guild, with Auto-link off by default, and delete the stored refusals ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **links:** read a profile on Link members only when staff pick the player ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **lookups:** keep answers about players for 3 hours, and show their age on Discord ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **lookups:** take a Guild key for the guild and its members, next to the application key ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **notifications:** always post guild notifications in the guild channel ([6b85007](https://github.com/kwissss/hybridge/commit/6b85007a884aa1ff4a6b68bbd0610b780e9363a9))
* **ranks:** promote with !nextrank, and give ranks by level or guild experience only there ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **ranks:** require a Hypixel key for automatic ranks ([1856ac2](https://github.com/kwissss/hybridge/commit/1856ac26dd7cbb18f0496ec0ac7f1bb3faa49126))
* **relay:** show Discord reactions to players' lines in the game ([#491](https://github.com/kwissss/hybridge/issues/491)) ([48ae2dd](https://github.com/kwissss/hybridge/commit/48ae2ddaa19d4e1b9dc7bbef160f83099d60c1ed))
* **telemetry:** name the player in traces and in the logs of joins, leaves, links, and new names ([6b85007](https://github.com/kwissss/hybridge/commit/6b85007a884aa1ff4a6b68bbd0610b780e9363a9))


### Bug Fixes

* **auto-ranks:** let the daily run wait for a leaderboard round that is about to start ([9a21723](https://github.com/kwissss/hybridge/commit/9a2172371e2e1cd31393943c3ee8fa73bd9ef673))
* **boop:** say at once that the bridge account is muted ([1856ac2](https://github.com/kwissss/hybridge/commit/1856ac26dd7cbb18f0496ec0ac7f1bb3faa49126))
* **coleweight:** keep a read that is on its way when ninjune.dev throttles the bridge ([9a21723](https://github.com/kwissss/hybridge/commit/9a2172371e2e1cd31393943c3ee8fa73bd9ef673))
* **commands:** limit the memory of the profiles that lookups such as !level and !skills keep ([26e4967](https://github.com/kwissss/hybridge/commit/26e49674350764b88bb8e6e092ab26cc73ae99d5))
* **commands:** shorten the end of a long /nextrank line in a grace period ([f95d2c5](https://github.com/kwissss/hybridge/commit/f95d2c5137925572f1381cd9110d473c6a05b8df))
* **commands:** write every list as "A, B, and C" ([f95d2c5](https://github.com/kwissss/hybridge/commit/f95d2c5137925572f1381cd9110d473c6a05b8df))
* **discord:** act on a post without a readable answer as one that is up ([#475](https://github.com/kwissss/hybridge/issues/475)) ([4cb303a](https://github.com/kwissss/hybridge/commit/4cb303a1b92664f98cca0d30e78002c6d2b82d3a))
* **discord:** keep the notice of a deleted message when the core's queue is full ([#503](https://github.com/kwissss/hybridge/issues/503)) ([91bb6c6](https://github.com/kwissss/hybridge/commit/91bb6c6099a72eafc1ab5f31d7d9cf934a89a13f))
* **hypixel:** stop the daily read of the guild, and delete the stored guild experience ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **joining:** check the ban, the switch, and the waitlist again before auto-accept takes a player ([8820f44](https://github.com/kwissss/hybridge/commit/8820f449e2f2ad7545f93937a1944ca82a810348))
* **joining:** drop a join request whose player a newer member list shows ([ee987c9](https://github.com/kwissss/hybridge/commit/ee987c97f3de12e151079de00d17df2486aa86c7))
* **joining:** end a join request card that was posted while Mojang was down ([8820f44](https://github.com/kwissss/hybridge/commit/8820f449e2f2ad7545f93937a1944ca82a810348))
* **joining:** end a join request card when a lookup of the UUID names its player ([ee987c9](https://github.com/kwissss/hybridge/commit/ee987c97f3de12e151079de00d17df2486aa86c7))
* **joining:** end the offer and the request card of a player who joined while the bridge was away ([8820f44](https://github.com/kwissss/hybridge/commit/8820f449e2f2ad7545f93937a1944ca82a810348))
* **joining:** keep a join request card open when only an older member list shows its player ([#474](https://github.com/kwissss/hybridge/issues/474)) ([48ce482](https://github.com/kwissss/hybridge/commit/48ce482c3cb008a8d089fb2e11af8df8898dbc8c))
* **joining:** let auto-accept follow a minimum that is set while it waits ([ee987c9](https://github.com/kwissss/hybridge/commit/ee987c97f3de12e151079de00d17df2486aa86c7))
* **joining:** let auto-accept follow a removed minimum, and name a player without a SkyBlock profile ([8820f44](https://github.com/kwissss/hybridge/commit/8820f449e2f2ad7545f93937a1944ca82a810348))
* **joining:** show a ban on a join request card that is on its way or open ([ee987c9](https://github.com/kwissss/hybridge/commit/ee987c97f3de12e151079de00d17df2486aa86c7))
* **member-list:** keep the roles of a renamed member while the list shows their old name ([#490](https://github.com/kwissss/hybridge/issues/490)) ([32d3ee3](https://github.com/kwissss/hybridge/commit/32d3ee399580bf40caf2823d63ea7e4c11e72a30))
* **minecraft:** send limbo again after Hypixel moves the bridge account ([3a5ce66](https://github.com/kwissss/hybridge/commit/3a5ce665e94eae9f3de50248ce16cc66650c44e9))
* **minecraft:** stop the hourly error about chat signing keys on long runs ([3a5ce66](https://github.com/kwissss/hybridge/commit/3a5ce665e94eae9f3de50248ce16cc66650c44e9))
* **motd:** do not read a line of the MOTD as a join, a leave, or a mute ([6b85007](https://github.com/kwissss/hybridge/commit/6b85007a884aa1ff4a6b68bbd0610b780e9363a9))
* **ranks:** keep a demotion from skipping a rank that nobody holds ([2ad3f18](https://github.com/kwissss/hybridge/commit/2ad3f18d1e52bb2701eb6b57b52a26dfdf06bd33))
* **relay:** name the newest emoji in the game ([#492](https://github.com/kwissss/hybridge/issues/492)) ([aa2232a](https://github.com/kwissss/hybridge/commit/aa2232a268a9d1bce96a8064f1807aaf7393f46a))
* **send-queue:** hold chat for 2 seconds after a login, when Hypixel drops it ([3a5ce66](https://github.com/kwissss/hybridge/commit/3a5ce665e94eae9f3de50248ce16cc66650c44e9))
* **waitlist:** show the right number on a new sign-up message, and keep only one open ([8820f44](https://github.com/kwissss/hybridge/commit/8820f449e2f2ad7545f93937a1944ca82a810348))


### Performance Improvements

* **minecraft:** run azalea's schedules 20 times a second ([3a5ce66](https://github.com/kwissss/hybridge/commit/3a5ce665e94eae9f3de50248ce16cc66650c44e9))
* **role-sync:** join full syncs that start while one still reads the members ([#482](https://github.com/kwissss/hybridge/issues/482)) ([ab83d1c](https://github.com/kwissss/hybridge/commit/ab83d1c86867d94dd5a9304da62dc68bf743b183))
* **role-sync:** list the server's members only when that is faster ([#489](https://github.com/kwissss/hybridge/issues/489)) ([f4ecd24](https://github.com/kwissss/hybridge/commit/f4ecd24d8f3c66004fa7006f15a87eace8a66953))

## [0.1.10](https://github.com/kwissss/hybridge/compare/0.1.9...0.1.10) (2026-12-27)


### Features

* **commands:** bold the result of each answer in the bridge channel ([#424](https://github.com/kwissss/hybridge/issues/424)) ([c2a0720](https://github.com/kwissss/hybridge/commit/c2a0720e4dbdebb2e9e16249d42493bd9e1fe881))
* **commands:** shorten the answers of boards and lookups ([#428](https://github.com/kwissss/hybridge/issues/428)) ([f2baa9d](https://github.com/kwissss/hybridge/commit/f2baa9d3c3e3c24a2f2d29b6a5e37e37aa1f05c5))


### Bug Fixes

* **config:** drop the notes that player names and UUIDs go to other services ([#435](https://github.com/kwissss/hybridge/issues/435)) ([9ad4b8d](https://github.com/kwissss/hybridge/commit/9ad4b8d0b0447e813a3c378f47796a44169663b0))
* **config:** say in the form labels that a place is one for coleweight ([#427](https://github.com/kwissss/hybridge/issues/427)) ([9046489](https://github.com/kwissss/hybridge/commit/90464895978446406b53f0049b770b4a8a0c1202))
* **discord:** try again to open a DM channel after a short failure ([4e409d9](https://github.com/kwissss/hybridge/commit/4e409d9975ad75d8c5d049df210678c18727d21e))

## [0.1.9](https://github.com/kwissss/hybridge/compare/0.1.8...0.1.9) (2026-12-26)


### Features

* **auto-ranks:** demote members who lose their coleweight place, after a week of grace ([9c10673](https://github.com/kwissss/hybridge/commit/9c10673c0cf771fa3e8c3cbb1c1c2265649d57ae))
* **coleweight:** bold parts of the answer in the bridge channel ([2d42625](https://github.com/kwissss/hybridge/commit/2d42625849b1bd16cbaa60561c2632f0633b6f78))
* **coleweight:** leave a percentage below 1% out of the answer ([2d42625](https://github.com/kwissss/hybridge/commit/2d42625849b1bd16cbaa60561c2632f0633b6f78))
* **coleweight:** show guild leaderboards of coleweight by week and month ([9c10673](https://github.com/kwissss/hybridge/commit/9c10673c0cf771fa3e8c3cbb1c1c2265649d57ae))
* **commands:** short help with categories, and help for one command ([#393](https://github.com/kwissss/hybridge/issues/393)) ([e6034a2](https://github.com/kwissss/hybridge/commit/e6034a2ef90d00e969d4e328680cf1ba3ced0a31))
* **competitions:** run guild competitions for the most coleweight ([9c10673](https://github.com/kwissss/hybridge/commit/9c10673c0cf771fa3e8c3cbb1c1c2265649d57ae))


### Bug Fixes

* **coleweight:** name the profile in the answer, which is shorter in the game ([d51a7bf](https://github.com/kwissss/hybridge/commit/d51a7bfcb214977124dd2ce37269cec213e0ae9d))
* **coleweight:** name the profile on the card of a join request ([d51a7bf](https://github.com/kwissss/hybridge/commit/d51a7bfcb214977124dd2ce37269cec213e0ae9d))
* **discord:** let no request wait for a body that never ends ([#403](https://github.com/kwissss/hybridge/issues/403)) ([099df67](https://github.com/kwissss/hybridge/commit/099df676fa906db7c4a08b306d1e1ad3031a49fa))
* **discord:** set slash commands only when they changed, and let no post wait for them ([#402](https://github.com/kwissss/hybridge/issues/402)) ([9aaee96](https://github.com/kwissss/hybridge/commit/9aaee96e080db5433d2134c45c4b9683850110e7))
* **discord:** try a post only once more after an error page that breaks off ([#415](https://github.com/kwissss/hybridge/issues/415)) ([5550929](https://github.com/kwissss/hybridge/commit/55509292d8749b63d84cefad3bba57d29c8fd392))
* **nextrank:** show no wrong amount of missing coleweight for a player with several profiles ([d51a7bf](https://github.com/kwissss/hybridge/commit/d51a7bfcb214977124dd2ce37269cec213e0ae9d))
* **online:** show a long list of online members on Discord ([9c10673](https://github.com/kwissss/hybridge/commit/9c10673c0cf771fa3e8c3cbb1c1c2265649d57ae))

## [0.1.8](https://github.com/kwissss/hybridge/compare/0.1.7...0.1.8) (2026-12-26)


### Features

* **coleweight:** show coleweight, and use the global place for joining and automatic ranks ([40d5fe7](https://github.com/kwissss/hybridge/commit/40d5fe77dbdcd03ad7439ef6479ecb5ede69a8b7))
* **commands:** a command prefix is one sign ([7f20c45](https://github.com/kwissss/hybridge/commit/7f20c45d1bf4ab9394171357b624d11a10269056))
* **commands:** put players outside the guild on the dice board ([#385](https://github.com/kwissss/hybridge/issues/385)) ([8e7e890](https://github.com/kwissss/hybridge/commit/8e7e890269fc612a77b2589c18ea32eb69fc5f85))
* **join:** send the join request card after 3 seconds at the latest ([40d5fe7](https://github.com/kwissss/hybridge/commit/40d5fe77dbdcd03ad7439ef6479ecb5ede69a8b7))
* **send-queue:** send a repeated Discord message again once, with an ending ([a25fa57](https://github.com/kwissss/hybridge/commit/a25fa57ded66e99c0e76997c88ac359218aabe80))


### Bug Fixes

* **boop:** answer Hypixel's cooldown and repeat refusals at once ([4fb711b](https://github.com/kwissss/hybridge/commit/4fb711b728e98b678441e6763560ab175e3e3c23))
* **commands:** drop the API settings steps from the answers of lookups ([#392](https://github.com/kwissss/hybridge/issues/392)) ([ad49da2](https://github.com/kwissss/hybridge/commit/ad49da2a1d90adbc98fa8eb6ecbb2e7a2be4d37a))
* **commands:** show an answer on Discord when the game shows it, after a refusal of the message ([a25fa57](https://github.com/kwissss/hybridge/commit/a25fa57ded66e99c0e76997c88ac359218aabe80))
* **discord:** show the signs of a prefix or a player name in an answer as typed ([7f20c45](https://github.com/kwissss/hybridge/commit/7f20c45d1bf4ab9394171357b624d11a10269056))
* **game:** send no finished guild command again after a refusal for speed ([4fb711b](https://github.com/kwissss/hybridge/commit/4fb711b728e98b678441e6763560ab175e3e3c23))
* **send-queue:** give a repeated answer an ending that Hypixel lets through ([a25fa57](https://github.com/kwissss/hybridge/commit/a25fa57ded66e99c0e76997c88ac359218aabe80))

## [0.1.7](https://github.com/kwissss/hybridge/compare/0.1.6...0.1.7) (2026-12-25)


### Features

* **chat-look:** remove the embed look, and show its lines as cards ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **chat:** ping a linked member when a player writes [@name](https://github.com/name) in the game ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **commands:** keep dice stats for each member and the guild ([8ac91be](https://github.com/kwissss/hybridge/commit/8ac91be62386b5c355f8ef2572d3ebc4c0a6fff3))
* **commands:** look up bestiary, dungeon floors, Kuudra, trophy fish, essence, and coins ([8ac91be](https://github.com/kwissss/hybridge/commit/8ac91be62386b5c355f8ef2572d3ebc4c0a6fff3))
* **commands:** show bazaar prices and the lowest BIN of an item ([8ac91be](https://github.com/kwissss/hybridge/commit/8ac91be62386b5c355f8ef2572d3ebc4c0a6fff3))
* **commands:** show secrets, class average, and slayer experience in the lookups ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **commands:** show the current mayor ([8ac91be](https://github.com/kwissss/hybridge/commit/8ac91be62386b5c355f8ef2572d3ebc4c0a6fff3))
* **commands:** show what a member needs for the next rank ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **inactivity:** tell a member when their notice ends, and spare them from the purge for 3 days ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))
* **join-requests:** offer an Invite button once a join request expired ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **join-requests:** show skills, Catacombs, and slayers on the join request card ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **login-notices:** remove the choice latest, which now counts as grouped ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **members-page:** sort the member list by last seen, and drop the guild experience from its rows ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **news:** announce Hypixel's scheduled maintenance ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))
* **panel:** show on the Staff page what each officer role can do ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **purge:** spare single members, and ask for the count before the kicks start ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))
* **send-queue:** say why a Discord message did not reach the game ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **telemetry:** give a full role sync a trace of its own ([a653c05](https://github.com/kwissss/hybridge/commit/a653c05280f8ded494817db193ee7c415f611167))


### Bug Fixes

* **auto-ranks:** do not promote a member again after an officer demoted them ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))
* **bans:** refuse a ban of the bridge account ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))
* **bans:** tell officers when a banned player is still in the guild ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))
* **commands:** leave the short names out of the help line in the game ([c802472](https://github.com/kwissss/hybridge/commit/c802472ee36aa502e2907992456375738020235f))
* **commands:** put the names of help that do not fit in one line on another ([8ac91be](https://github.com/kwissss/hybridge/commit/8ac91be62386b5c355f8ef2572d3ebc4c0a6fff3))
* **joining:** check the SkyBlock level of the player's best profile ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))
* **send-queue:** take back the error reaction when a line shows up in the game late ([a653c05](https://github.com/kwissss/hybridge/commit/a653c05280f8ded494817db193ee7c415f611167))
* **server:** ignore answers from the old server after a move ([a653c05](https://github.com/kwissss/hybridge/commit/a653c05280f8ded494817db193ee7c415f611167))
* **waitlist:** check the minimum SkyBlock level when a player joins the waitlist ([6473d9c](https://github.com/kwissss/hybridge/commit/6473d9ccf4620590e7e257cbb1754b2d1bc3e011))


### Performance Improvements

* **role-sync:** read all linked members with one list in a full sync ([a653c05](https://github.com/kwissss/hybridge/commit/a653c05280f8ded494817db193ee7c415f611167))

## [0.1.6](https://github.com/kwissss/hybridge/compare/0.1.5...0.1.6) (2026-12-24)


### Features

* **commands:** add 8ball, coinflip, dice, and pick ([9175de0](https://github.com/kwissss/hybridge/commit/9175de08bd6c5fe86c50f62e6ee126b89bad313c))
* **commands:** let /reconnect start a new session after a stop reason ([69f7dad](https://github.com/kwissss/hybridge/commit/69f7dad136b7a6314949a0a6aa155f4041c812e0))
* **commands:** optional Soopy commands with their own prefix ([69f7dad](https://github.com/kwissss/hybridge/commit/69f7dad136b7a6314949a0a6aa155f4041c812e0))
* **config:** put the command settings on a page of their own ([9175de0](https://github.com/kwissss/hybridge/commit/9175de08bd6c5fe86c50f62e6ee126b89bad313c))
* **debug:** let one test webhook write as a member ([9175de0](https://github.com/kwissss/hybridge/commit/9175de08bd6c5fe86c50f62e6ee126b89bad313c))
* **debug:** send any game line with /raw while a debug setting is on ([69f7dad](https://github.com/kwissss/hybridge/commit/69f7dad136b7a6314949a0a6aa155f4041c812e0))
* **role-sync:** sync a linked member who rejoins the Discord server ([69f7dad](https://github.com/kwissss/hybridge/commit/69f7dad136b7a6314949a0a6aa155f4041c812e0))


### Bug Fixes

* **commands:** ignore what follows the arguments of a command ([69f7dad](https://github.com/kwissss/hybridge/commit/69f7dad136b7a6314949a0a6aa155f4041c812e0))
* **commands:** keep a banned or muted member's slash commands out of the game ([9175de0](https://github.com/kwissss/hybridge/commit/9175de08bd6c5fe86c50f62e6ee126b89bad313c))
* **commands:** leave the short names out of !help in the game when its line does not fit ([9175de0](https://github.com/kwissss/hybridge/commit/9175de08bd6c5fe86c50f62e6ee126b89bad313c))
* **minecraft:** stay offline after a stop reason instead of logging in once more ([69f7dad](https://github.com/kwissss/hybridge/commit/69f7dad136b7a6314949a0a6aa155f4041c812e0))
* **role-sync:** do not ask staff to remove a role that the member should have again ([b93c5d8](https://github.com/kwissss/hybridge/commit/b93c5d8df6aed405146699fe9f2a8b5c4f74bcd5))
* **store:** warn when a read leaves out rows that it cannot read ([b93c5d8](https://github.com/kwissss/hybridge/commit/b93c5d8df6aed405146699fe9f2a8b5c4f74bcd5))
* **waitlist:** close the offer DM when the offer ends before Discord returns its ID ([b93c5d8](https://github.com/kwissss/hybridge/commit/b93c5d8df6aed405146699fe9f2a8b5c4f74bcd5))
* **waitlist:** close the offer DM when the player joins the guild ([b93c5d8](https://github.com/kwissss/hybridge/commit/b93c5d8df6aed405146699fe9f2a8b5c4f74bcd5))
* **waitlist:** end every offer of a player who joins the guild ([69f7dad](https://github.com/kwissss/hybridge/commit/69f7dad136b7a6314949a0a6aa155f4041c812e0))

## [0.1.5](https://github.com/kwissss/hybridge/compare/0.1.4...0.1.5) (2026-12-22)


### Features

* **commands:** add a switch for prefix commands in the game ([65dc278](https://github.com/kwissss/hybridge/commit/65dc278b1e3ab3263fc1c803eb98cdb7beede4bc))
* **commands:** show the week's guild experience in /top and on the member card ([65dc278](https://github.com/kwissss/hybridge/commit/65dc278b1e3ab3263fc1c803eb98cdb7beede4bc))
* **link-members:** suggest a nickname that contains the name only when it is the one match ([65dc278](https://github.com/kwissss/hybridge/commit/65dc278b1e3ab3263fc1c803eb98cdb7beede4bc))
* **link-members:** suggest profile names without the Server Members intent ([4f1cc14](https://github.com/kwissss/hybridge/commit/4f1cc1464deee485041749d26b843ae3b93944f3))
* **lookups:** look up the linked player when a Discord command names nobody ([65dc278](https://github.com/kwissss/hybridge/commit/65dc278b1e3ab3263fc1c803eb98cdb7beede4bc))
* **news:** announce new mayors, elections, and SkyBlock festivals ([4f1cc14](https://github.com/kwissss/hybridge/commit/4f1cc1464deee485041749d26b843ae3b93944f3))
* **panel:** show the version of Hybridge in /config ([65dc278](https://github.com/kwissss/hybridge/commit/65dc278b1e3ab3263fc1c803eb98cdb7beede4bc))
* **store:** back up the database once a day ([4f1cc14](https://github.com/kwissss/hybridge/commit/4f1cc1464deee485041749d26b843ae3b93944f3))
* **telemetry:** measure the wait in each queue with hybridge.queue.wait ([20b5048](https://github.com/kwissss/hybridge/commit/20b50488b1a203f35e408bcad273abdc66c669c9))
* **telemetry:** write trace_id and span_id as top-level fields of the JSON logs, in place of span.trace_id ([83c6bb6](https://github.com/kwissss/hybridge/commit/83c6bb67d51c5f261d7adc51e76917232cdacecd))


### Bug Fixes

* **auto-link:** drop the answer of a member search after a move to another server ([4f1cc14](https://github.com/kwissss/hybridge/commit/4f1cc1464deee485041749d26b843ae3b93944f3))
* **discord:** keep unreadable gateway events, which can hold an interaction token, out of the logs ([20b5048](https://github.com/kwissss/hybridge/commit/20b50488b1a203f35e408bcad273abdc66c669c9))
* **discord:** try a post again after an error page that is not JSON ([20b5048](https://github.com/kwissss/hybridge/commit/20b50488b1a203f35e408bcad273abdc66c669c9))
* **guild-data:** keep the new join date of a member who leaves and comes back ([65dc278](https://github.com/kwissss/hybridge/commit/65dc278b1e3ab3263fc1c803eb98cdb7beede4bc))
* **links:** take the old player's join roles when a member links another player ([1c993bc](https://github.com/kwissss/hybridge/commit/1c993bccd2f574c16fe8eecc42590d40806d338f))
* **login:** keep unreadable login answers and stored tokens, which can hold a token, out of the logs and alerts ([20b5048](https://github.com/kwissss/hybridge/commit/20b50488b1a203f35e408bcad273abdc66c669c9))
* **member-list:** learn the rank of a new member soon after the join ([180f90c](https://github.com/kwissss/hybridge/commit/180f90c006b3924a99ffce4e849cc3ef73f8e36b))
* **panel:** turn a page yellow for every problem that it shows ([180f90c](https://github.com/kwissss/hybridge/commit/180f90c006b3924a99ffce4e849cc3ef73f8e36b))
* **role-sync:** count a role change only once Discord confirms it ([1c993bc](https://github.com/kwissss/hybridge/commit/1c993bccd2f574c16fe8eecc42590d40806d338f))
* **role-sync:** keep the dropped roles of a sync run across a restart ([1c993bc](https://github.com/kwissss/hybridge/commit/1c993bccd2f574c16fe8eecc42590d40806d338f))
* **telemetry:** end the span of an event when its last work ends ([83c6bb6](https://github.com/kwissss/hybridge/commit/83c6bb67d51c5f261d7adc51e76917232cdacecd))
* **telemetry:** keep the full text of an error out of the exported logs and traces ([20b5048](https://github.com/kwissss/hybridge/commit/20b50488b1a203f35e408bcad273abdc66c669c9))
* **telemetry:** mark the span of an event as failed when one of its actions fails ([83c6bb6](https://github.com/kwissss/hybridge/commit/83c6bb67d51c5f261d7adc51e76917232cdacecd))
* **telemetry:** start the span of a queued action with its work ([20b5048](https://github.com/kwissss/hybridge/commit/20b50488b1a203f35e408bcad273abdc66c669c9))
* **waitlist:** end a player's offer when they are banned ([180f90c](https://github.com/kwissss/hybridge/commit/180f90c006b3924a99ffce4e849cc3ef73f8e36b))


### Performance Improvements

* **telemetry:** leave the default attributes of tracing-opentelemetry out of spans ([83c6bb6](https://github.com/kwissss/hybridge/commit/83c6bb67d51c5f261d7adc51e76917232cdacecd))

## [0.1.4](https://github.com/kwissss/hybridge/compare/0.1.3...0.1.4) (2026-12-22)


### Features

* **auto-link:** show the link notice in private, with a button that keeps the link ([#290](https://github.com/kwissss/hybridge/issues/290)) ([ff84eb8](https://github.com/kwissss/hybridge/commit/ff84eb89cf77cc939534ff822bd99a28fca273f8))
* **login-notices:** gather login notices into one post, and fix posts and edits around it ([#284](https://github.com/kwissss/hybridge/issues/284)) ([e7a6f05](https://github.com/kwissss/hybridge/commit/e7a6f05ad84c2f511057154b0c346b83b5885a95))
* **notices:** name the new version after an update, and build releases from their tag ([#288](https://github.com/kwissss/hybridge/issues/288)) ([2e2b3f4](https://github.com/kwissss/hybridge/commit/2e2b3f4567e4ffe1be4a2016f12aa4af708f75a6))
* **role-sync:** run role sync and auto-link without a guild channel ([4fd13e1](https://github.com/kwissss/hybridge/commit/4fd13e1e3e3e6aae9563b2271305edb67dcfc56d))
* **server:** keep the settings when the bot is removed and comes back ([4fd13e1](https://github.com/kwissss/hybridge/commit/4fd13e1e3e3e6aae9563b2271305edb67dcfc56d))


### Bug Fixes

* **auto-link:** forget after a day that Discord refused a member's DM ([4fd13e1](https://github.com/kwissss/hybridge/commit/4fd13e1e3e3e6aae9563b2271305edb67dcfc56d))
* **link-members:** read from the application's flags whether the bot has the Server Members intent ([4fd13e1](https://github.com/kwissss/hybridge/commit/4fd13e1e3e3e6aae9563b2271305edb67dcfc56d))


### Performance Improvements

* **role-sync:** read a member once in each role sync when nickname exempt roles are set ([4fd13e1](https://github.com/kwissss/hybridge/commit/4fd13e1e3e3e6aae9563b2271305edb67dcfc56d))

## [0.1.3](https://github.com/kwissss/hybridge/compare/0.1.2...0.1.3) (2026-12-22)


### Bug Fixes

* check waiting role jobs, keep a banned player's kick short, and read the profile of a player who joins ([#265](https://github.com/kwissss/hybridge/issues/265)) ([eaf4a7b](https://github.com/kwissss/hybridge/commit/eaf4a7b0c351e99b842441c32b7934ec88e249cd))
* keep roles through a name change, relay forwarded messages, and warn about unreadable settings ([#268](https://github.com/kwissss/hybridge/issues/268)) ([d2f5b4d](https://github.com/kwissss/hybridge/commit/d2f5b4dfec98b912e4d3f04ca97efc1beba26024))
* read more of Hypixel's game lines and log good news at INFO ([#253](https://github.com/kwissss/hybridge/issues/253)) ([5d737e5](https://github.com/kwissss/hybridge/commit/5d737e5d6c75b7f76a62f1c4d63bc95ede2a9aed))

## [0.1.2](https://github.com/kwissss/hybridge/compare/0.1.1...0.1.2) (2026-12-21)


### Bug Fixes

* **minecraft:** reconnect a silent connection and cut idle CPU ([#250](https://github.com/kwissss/hybridge/issues/250)) ([8104643](https://github.com/kwissss/hybridge/commit/81046432d8f1db0d398b8eebf18742414bcc9945))

## [0.1.1](https://github.com/kwissss/hybridge/compare/0.1.0...0.1.1) (2026-12-21)


### Features

* **auto-ranks:** keep SkyBlock levels across restarts, and fix the store ([#214](https://github.com/kwissss/hybridge/issues/214)) ([fefaf74](https://github.com/kwissss/hybridge/commit/fefaf74caf42080e063211b96c5d1ae9c1632825))
* **guild-data:** keep daily guild experience, and run schema entries in one transaction ([#217](https://github.com/kwissss/hybridge/issues/217)) ([35fdf9c](https://github.com/kwissss/hybridge/commit/35fdf9ca6caf60ff96a38da353fceb6e26ffee75))
* report and recover from core stops and stalls ([#218](https://github.com/kwissss/hybridge/issues/218)) ([c2919b3](https://github.com/kwissss/hybridge/commit/c2919b3ddb3785b9dfe6a301c42fd698b7410964))


### Bug Fixes

* **discord:** follow Discord's request rules, give audit log reasons, and reply to a muted member once per period ([#240](https://github.com/kwissss/hybridge/issues/240)) ([53831bf](https://github.com/kwissss/hybridge/commit/53831bfde6755db4c50311fca3a778eb3a6d8f5f))
* **discord:** match the setup steps to the portal, and post cards without Embed Links ([#234](https://github.com/kwissss/hybridge/issues/234)) ([a602349](https://github.com/kwissss/hybridge/commit/a602349aabb33a2e2c1aee3bca3e04f2ef47da4d))
* **discord:** name a fatal close's cause, take the app ID from READY, and register commands in the bridge's server only ([#239](https://github.com/kwissss/hybridge/issues/239)) ([e251b5b](https://github.com/kwissss/hybridge/commit/e251b5b32c25747a38d3013612afd3e6bda96ce4))
* hold up under short Hypixel and Mojang failures and unexpected answers ([#235](https://github.com/kwissss/hybridge/issues/235)) ([008c90b](https://github.com/kwissss/hybridge/commit/008c90b7e160a282b3df793809f38d906cd1983a))
* **hooks:** run oxfmt without its stdin diff in the pre-commit hook ([19f8fc0](https://github.com/kwissss/hybridge/commit/19f8fc0f6d556cebae4c5531901a7229665b742f))
* **role-sync:** one gate for what the bot may change, and notice deleted channels, messages, and roles ([#236](https://github.com/kwissss/hybridge/issues/236)) ([1a5cdae](https://github.com/kwissss/hybridge/commit/1a5cdae08c4e866ac1f39daa8a383072fa095bdf))
* **store:** run the full integrity check at the start ([#181](https://github.com/kwissss/hybridge/issues/181)) ([6603f3b](https://github.com/kwissss/hybridge/commit/6603f3b6e47d76712b2b1fcbf2d21b65fd44abf7))


### Performance Improvements

* relay chat faster, and fail stale lines fast ([#223](https://github.com/kwissss/hybridge/issues/223)) ([9cb4bf2](https://github.com/kwissss/hybridge/commit/9cb4bf2599fa0aacfd286a9e7dab571b337c71dd))

## 0.1.0 (2026-12-20)


### ⚠ BREAKING CHANGES

* guild management in /config ([#88](https://github.com/kwissss/hybridge/issues/88))
* one SQLite store, the /config panel, auto-links, and a Helm chart ([#35](https://github.com/kwissss/hybridge/issues/35))
* look up SkyBlock levels and move the bridge channel settings ([#30](https://github.com/kwissss/hybridge/issues/30))

### Features

* add the release pipeline, README, and deployment examples ([#23](https://github.com/kwissss/hybridge/issues/23)) ([dc55be8](https://github.com/kwissss/hybridge/commit/dc55be841831f53bac517ef3a1995207dd3dcc5f))
* add walking skeleton with configuration, health, logs, and image ([#22](https://github.com/kwissss/hybridge/issues/22)) ([76dd991](https://github.com/kwissss/hybridge/commit/76dd9911aa84a6098e45a61bdb7df4ab60cce79b))
* export traces, metrics, and logs over OpenTelemetry ([#96](https://github.com/kwissss/hybridge/issues/96)) ([25e525d](https://github.com/kwissss/hybridge/commit/25e525d507da4fde8e2edc21ca6656da12bc24b8))
* guild management in /config ([#88](https://github.com/kwissss/hybridge/issues/88)) ([7e20726](https://github.com/kwissss/hybridge/commit/7e207261dfd792dbbfb431466a96ac59c08bfcc3))
* look up SkyBlock levels and move the bridge channel settings ([#30](https://github.com/kwissss/hybridge/issues/30)) ([c5b15ec](https://github.com/kwissss/hybridge/commit/c5b15ec4f5465cc1c649ae0b2f3823de5af7f2e6))
* moderation, guild management, account linking, and role sync ([#31](https://github.com/kwissss/hybridge/issues/31)) ([518dd75](https://github.com/kwissss/hybridge/commit/518dd75d82dd2d290fe4c27f0202a2206287195f))
* officer tools, /config by topic, role and nickname sync, member linking, and app emoji marks ([#154](https://github.com/kwissss/hybridge/issues/154)) ([4100a6a](https://github.com/kwissss/hybridge/commit/4100a6af833efb8106533a6efd69cafde868b22b))
* one SQLite store, the /config panel, auto-links, and a Helm chart ([#35](https://github.com/kwissss/hybridge/issues/35)) ([1497461](https://github.com/kwissss/hybridge/commit/1497461eed1925be1c1fbda8da1999cef36b0884))
* relay guild chat to Discord ([#24](https://github.com/kwissss/hybridge/issues/24)) ([fe4672c](https://github.com/kwissss/hybridge/commit/fe4672c9848ae2c1f0fd6cee711a48dbc01fb731))
* two-way relay, guild activity, commands, and operator tools ([#27](https://github.com/kwissss/hybridge/issues/27)) ([7e966ab](https://github.com/kwissss/hybridge/commit/7e966aba893eedf3ef687feab18a1d0bf128b02e))


### Bug Fixes

* cap in-game commands at 255 bytes ([937c1ff](https://github.com/kwissss/hybridge/commit/937c1ff17a5e14248d8a737a906d47e73c185497))
* **deps:** take azalea 0.17.0 from crates.io, with tooling follow-ups ([#101](https://github.com/kwissss/hybridge/issues/101)) ([c9268b8](https://github.com/kwissss/hybridge/commit/c9268b8d4225b96ddde79e895eea6f63a2081daa))
* **deps:** update rust crate rusqlite to 0.44.0 ([#80](https://github.com/kwissss/hybridge/issues/80)) ([9a11d5a](https://github.com/kwissss/hybridge/commit/9a11d5a6eb70c242e3bb97b5e5d478b20505e4de))
