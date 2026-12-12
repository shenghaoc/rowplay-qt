# Replay environment maps

This directory contains surface maps for the baked venues. The venue is
generic. The maps do not show a real route, venue, weather or time of day.
The application loads no asset from the network.

Each set is a 512 px derivative of the Poly Haven 1K JPEG maps, resized and
compressed again. The licence of each set is
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The rows in
`ASSET_PROVENANCE.md` and the pins in
`crates/rowplay-app/tests/asset_hashes.rs` cover each file.

## Use by tier

`texture_sets_for` in `crates/rowplay-viewmodel/src/replay/tier.rs` gives
the sets of each sport and tier.

- Low and Medium load no set.
- High loads the diffuse map and the roughness map of each set.
- Ultra adds the OpenGL normal map of each set.

| Sport | Sets at High | Sets at Ultra |
| --- | --- | --- |
| RowErg | `aerial-grass-rock`, `forrest-ground-01`, `dry-river-pebbles`, `leafy-grass`, `forest-leaves-04`, `bark-brown-01`, `brown-planks-03`, `cobblestone-floor-03` | the same eight |
| SkiErg | `snow-02`, `rock-01`, `bark-brown-01`, `forest-leaves-04` | the same four and `brown-planks-03` |
| BikeErg | `brushed-concrete-2`, `concrete-floor-painted`, `brown-planks-03`, `wood-floor` | the same four |

If a tier budget changes, change this table in the same commit.

## Sets

The surface column gives the use of the set in the web venue builder.

| Directory | Poly Haven asset | Creator | Retrieved | Surface |
| --- | --- | --- | --- | --- |
| `snow-02` | [Snow 02](https://polyhaven.com/a/snow_02) | Rob Tuytel | 2026-07-25 | SkiErg piste |
| `rock-01` | [Rock 01](https://polyhaven.com/a/rock_01) | Rob Tuytel | 2026-07-26 | SkiErg rock shoulder |
| `wood-floor` | [Wood Floor](https://polyhaven.com/a/wood_floor) | Dimitrios Savva | 2026-07-26 | The web's BikeErg track surface. The app does not draw it. |
| `aerial-grass-rock` | [Aerial Grass Rock](https://polyhaven.com/a/aerial_grass_rock) | Rob Tuytel | 2026-07-25 | RowErg grass banks and island lawn |
| `forrest-ground-01` | [Forest Ground 01](https://polyhaven.com/a/forrest_ground_01) | Rob Tuytel | 2026-07-25 | RowErg earth banks and island ground |
| `brown-planks-03` | [Brown Planks 03](https://polyhaven.com/a/brown_planks_03) | Rob Tuytel | 2026-07-25 | RowErg decks and pavilions, BikeErg track and safety boards, SkiErg terrace (Ultra) |
| `bark-brown-01` | [Bark Brown 01](https://polyhaven.com/a/bark_brown_01) | Rob Tuytel | 2026-07-25 | RowErg and SkiErg pine trunks |
| `forest-leaves-04` | [Forest Leaves 04](https://polyhaven.com/a/forest_leaves_04) | Rob Tuytel | 2026-07-25 | RowErg and SkiErg tree canopies, RowErg wooded shore |
| `leafy-grass` | [Leafy Grass](https://polyhaven.com/a/leafy_grass) | Charlotte Baglioni | 2026-07-25 | RowErg reed beds and shore grass |
| `dry-river-pebbles` | [Dry River Pebbles](https://polyhaven.com/a/dry_river_pebbles) | Amal Kumar | 2026-07-25 | RowErg waterline and island beach |
| `brushed-concrete-2` | [Brushed Concrete 2](https://polyhaven.com/a/brushed_concrete_2) | Dimitrios Savva (Photography), Dario Barresi (Processing) | 2026-07-25 | BikeErg arena slab and infield |
| `cobblestone-floor-03` | [Cobblestone Floor 03](https://polyhaven.com/a/cobblestone_floor_03) | Rob Tuytel | 2026-07-25 | RowErg campus paths |
| `concrete-floor-painted` | [Concrete Floor Painted](https://polyhaven.com/a/concrete_floor_painted) | Rob Tuytel | 2026-07-25 | BikeErg wall and staging bays |

The asset id of Poly Haven for Forest Ground 01 has the spelling
`forrest_ground_01`.

## Files

The MD5 column is the value of the source 1K map in the public asset API of
Poly Haven.

| File | SHA-256 | Source MD5 |
| --- | --- | --- |
| `snow-02/snow-diffuse-512.jpg` | `0ae627f87a222d82dfe2f311ef1ba427432fdc58268d4cbcfbbff7764f4f6492` | `fc54766c6b36ff298699115a619d440b` |
| `snow-02/snow-roughness-512.jpg` | `507717de6130d18c2c057ffbc4ae1575a32a5ea26e338deff6827032c4d5399f` | `1dbae0269e53dbf80d4fd1c4335f25a2` |
| `snow-02/snow-normal-gl-512.jpg` | `5bc9092efa6c2d73cd6b0f04c9ed790b4c3beeed4400938911eb405918a5cc0e` | `f16b5701f9ad521cdd6af10c1d6d2b48` |
| `rock-01/rock-01-diffuse-512.jpg` | `1ee06fb1752c9eab2b21d7e89e7912efd5981b923e72a6e30f5ce4c3e3bc5898` | `5897cd4496982b03cad0c3e2358486c0` |
| `rock-01/rock-01-roughness-512.jpg` | `511ba59e965cdc61ee16d30cfc5b5e19cec2e99986945cc48cad0e14767766d0` | `d524d822733ce9958a74ef89285ca99b` |
| `rock-01/rock-01-normal-gl-512.jpg` | `6025fd703dd261b8edcbb39b21223a850f291b1b8e7564f80d7037b48160b087` | `d5a1d0797aaeb1ac3520504911058903` |
| `wood-floor/wood-floor-diffuse-512.jpg` | `763103fd5fb60cc18b1f3764bff98fbb666ab0c74512ec90f8f12626f59cb50e` | `b7e927d2bf2f8f103820ff3890c8407c` |
| `wood-floor/wood-floor-roughness-512.jpg` | `6a639e0d23c6133df3a7906a8aa0ebdadfe9dba0472221dc21d7dc16fe2bcdc4` | `36146634f1dbd1bc30cd071857584c10` |
| `wood-floor/wood-floor-normal-gl-512.jpg` | `0096fb6be668196d968459efd93cd482e16a6f62fd8b86807346930fb6a58613` | `620f174d2c09b579c5d02d37b2106668` |
| `aerial-grass-rock/aerial-grass-rock-diffuse-512.jpg` | `0ba2f50ac5472ea90f9a7110ae8805402592997e0f0c6e5f0ac33c8f3a3e2e34` | `e920ce36afd0abff000b8366d3d768d3` |
| `aerial-grass-rock/aerial-grass-rock-roughness-512.jpg` | `dc7c447546f9b9439b57d1a1ee730f6785c1d6189891ae2d9211949982f4e8fb` | `f78c5cdc565f990299ae7c5a81f68cf7` |
| `aerial-grass-rock/aerial-grass-rock-normal-gl-512.jpg` | `7186ea4554c8a657869af2e5441503126b1060d4008798c2526bf229d58af653` | `c8aa4c4f09b113cc7edef89ddeaccad9` |
| `forrest-ground-01/forrest-ground-01-diffuse-512.jpg` | `655b2425d9b18d150c4a7854002e9c71ed1c321f72a8b2f929436ea557af0acb` | `236e7d928f5e357a194fd92de189cbe4` |
| `forrest-ground-01/forrest-ground-01-roughness-512.jpg` | `632e6bc9faf39d25afae2af708524e7a30e4daf05eba6eee7f6b66923e79958d` | `72dacf5b829cafc025f08ca64e92e5eb` |
| `forrest-ground-01/forrest-ground-01-normal-gl-512.jpg` | `07b8bb3fa23ceb43b6f5ebdccdb49786f78222ab16a33941597c577b87e25938` | `ba4265df25aea293913d004b69ef9ab0` |
| `brown-planks-03/brown-planks-03-diffuse-512.jpg` | `3b53a63afb2a1ce6ee1fa45e6c7bab5b0241cb5f03f267e8c223b3e7694b66c2` | `6c9fdc21afcdf171d0a39999392a70f4` |
| `brown-planks-03/brown-planks-03-roughness-512.jpg` | `edc3f1996678a5d3ba5a306180ff6b4a0d0364b9cbdcf4e2ef0362cafbf0e3ee` | `7c205220c96d8fc72b1fae2ae8d7ccb6` |
| `brown-planks-03/brown-planks-03-normal-gl-512.jpg` | `6ef4b139a08ef9f0bf75e84c0182176d5866fa2e4364c0ba5685b45e16834f37` | `4944cb903b7d7c4029310deb8a51d69e` |
| `bark-brown-01/bark-brown-01-diffuse-512.jpg` | `3a5c636bf35244e6bf436b5a5da999f29efffa04882c24d42387f80ec9e21049` | `b6d5dcde10b7cd1b36d70cd33a34724a` |
| `bark-brown-01/bark-brown-01-roughness-512.jpg` | `c8392e995cb7040fc022fba4099dcbced67662a3a52ba99c4b7452c627e4b7c0` | `b7a1aa42ecf0b30aba7f587769d13910` |
| `bark-brown-01/bark-brown-01-normal-gl-512.jpg` | `572f31a0c68bd0ecd3b1680ae939cb669db901419850525edf0261caf5143170` | `8ae9907be7ce562c11aab619615d30d4` |
| `forest-leaves-04/forest-leaves-04-diffuse-512.jpg` | `0c4a19d3e4f81ac2bd28475d1c0c15e0b951cf68e6b35a72ec48bdd790331b47` | `4ab1368d2d0d7fee652caa5f71f706bf` |
| `forest-leaves-04/forest-leaves-04-roughness-512.jpg` | `001bfa94e88d2debe0b3f91c8aa72577a6d4db4e79392ba9d0354b1c86d5b925` | `60a2f7467861802b99c55480f8ac0801` |
| `forest-leaves-04/forest-leaves-04-normal-gl-512.jpg` | `d3b4bed87b801470ec1567bb582a618883ce06e6051298db38731a28362c4644` | `ca21a728629bf25d9dcbe327e0f005db` |
| `leafy-grass/leafy-grass-diffuse-512.jpg` | `92cd6d767e9502ab4d8b1aed49b6f40e16d4b9c761020e833681fabe371506d4` | `0dbc071e91d6905edfcfbe8eb785a1ab` |
| `leafy-grass/leafy-grass-roughness-512.jpg` | `6cca720bf619d284bedd2dac4be5a6126a3abfa566fc410312efdb9f0392391d` | `05f6bb1383e12b327727d313c5899cf2` |
| `leafy-grass/leafy-grass-normal-gl-512.jpg` | `946fc165aa732befa8bbfe55073c66d1662c2463998bc24cfeb37afd32f8afaa` | `8279e096e204ea326d57a318869f99df` |
| `dry-river-pebbles/dry-river-pebbles-diffuse-512.jpg` | `717c0d224a024e72909504dbbe9e26f85914894067b29c909a5241df0b526662` | `970ed34655bdf437d6016b130742668f` |
| `dry-river-pebbles/dry-river-pebbles-roughness-512.jpg` | `cebf7ff77629c6ea308bfc46358314a515aeb59d076153a58712a87159cd1470` | `8e07eb86e5850fc7568344009b2065ef` |
| `dry-river-pebbles/dry-river-pebbles-normal-gl-512.jpg` | `a35aeba24d6e3744771053a5e9074d29a89afbee185bfc6917dc87245085db6d` | `309cc625d2f3834f281720bdd1d8cdbe` |
| `brushed-concrete-2/brushed-concrete-2-diffuse-512.jpg` | `e0552acd803f63c2e055aac8c096f5a1dddc4668cd3008017bcdc0f46a2e173f` | `a8dcaf190900eff56de4571eef76cb7d` |
| `brushed-concrete-2/brushed-concrete-2-roughness-512.jpg` | `500e543fa6bf4a14a43233352ff6273b326ab63f0e49b5d0af14edb729e43f55` | `c77b5b219f98aa5e458d183c9700fde2` |
| `brushed-concrete-2/brushed-concrete-2-normal-gl-512.jpg` | `18a8e69e29c18478b07ac00cdb4ceada80f3be3a5fdfd4a0b3b05824ba2fd7b4` | `83544a8457287355d3c854791b7e7915` |
| `cobblestone-floor-03/cobblestone-floor-03-diffuse-512.jpg` | `999a8745fbf6996860e9c64995728c97185032389201931b29ff6f80691ff0e9` | `d5e23f634ea666527747ea22734d1984` |
| `cobblestone-floor-03/cobblestone-floor-03-roughness-512.jpg` | `daeab61257a199ae69efd7ecd278f7555ed5a68ef0ba4f43fa9f7e8c492e7281` | `e136999af6faa42d51aef4ddfe9e7b87` |
| `cobblestone-floor-03/cobblestone-floor-03-normal-gl-512.jpg` | `947b46c737dbfe5890e264636ec437be09665a8a227a11c8b8228eec4089c335` | `714091302c0177ff073ee385a07800e5` |
| `concrete-floor-painted/concrete-floor-painted-diffuse-512.jpg` | `19c89793bd4a07d5f233799a0a372da2faa58b9ecf50d47220e762ba9101dd1e` | `07cee8ac8966a2f84fd7bc2ecb416de9` |
| `concrete-floor-painted/concrete-floor-painted-roughness-512.jpg` | `0ba04433f0a61569d4e1d19eef1e947364ad43280b92ebb0e4c7bf5cd98cc613` | `5af13a648433a32f7b3b4d6ac51a4b4c` |
| `concrete-floor-painted/concrete-floor-painted-normal-gl-512.jpg` | `20253d5ec67097b4ee522afd787e926396add5c55a2565bc40fe3917ccecb66a` | `95eeeb46f335e3b4ba76340193dc1b7d` |
