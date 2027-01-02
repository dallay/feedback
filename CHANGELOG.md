# Changelog

## [0.18.1](https://github.com/dallay/feedback/compare/v0.18.0...v0.18.1) (2027-01-02)


### Chores

* **deploy:** promote Margindrop v0.18.0 ([#278](https://github.com/dallay/feedback/issues/278)) ([335ca87](https://github.com/dallay/feedback/commit/335ca87aa271311b47d7b9be0c50cb5c7b45dd9c))

## [0.18.0](https://github.com/dallay/feedback/compare/v0.17.2...v0.18.0) (2027-01-01)


### Features

* **a11y:** wire field aria-describedby via provide/inject context ([#267](https://github.com/dallay/feedback/issues/267)) ([f567c75](https://github.com/dallay/feedback/commit/f567c759ea9069f06903a9b1add5cb1e1b349867))
* **feedback:** add synchronous CSV and JSON export ([#273](https://github.com/dallay/feedback/issues/273)) ([dd9bc79](https://github.com/dallay/feedback/commit/dd9bc79b7affffbdc60a15e5aa71d4575f17cd3f))
* **triage:** add prefilled GitHub and Linear issue launcher ([#274](https://github.com/dallay/feedback/issues/274)) ([296de25](https://github.com/dallay/feedback/commit/296de253f8440d67174eef0a59fcd57617ab6e8a))


### Bug Fixes

* **test:** unify frontend test and coverage globs ([#262](https://github.com/dallay/feedback/issues/262)) ([a17bf8c](https://github.com/dallay/feedback/commit/a17bf8cd310bebd39359f6a8d6c7f497f4bbd952))
* **triage:** make duplicate picker combobox accessible ([#268](https://github.com/dallay/feedback/issues/268)) ([e378681](https://github.com/dallay/feedback/commit/e378681ea9fb1d716be011af55fd812f8d3eaaa8))
* **ui:** recalibrate contrast tokens and shared focus rings ([#266](https://github.com/dallay/feedback/issues/266)) ([a07f841](https://github.com/dallay/feedback/commit/a07f8411706471465f4caa1b017877ab232c12d9))


### Performance

* **attachments:** batch outbox enqueue and async deletion draining ([#270](https://github.com/dallay/feedback/issues/270)) ([703aab3](https://github.com/dallay/feedback/commit/703aab3dc22654e111372c7a77e2b3991f60b254))
* **feedback:** add pg_trgm GIN indexes and use NOT EXISTS ([#271](https://github.com/dallay/feedback/issues/271)) ([e7b3a30](https://github.com/dallay/feedback/commit/e7b3a308f30dafecb9e7df27080e4297353c6127))
* **widget:** replace UI wrappers with native controls and dedicated build ([#269](https://github.com/dallay/feedback/issues/269)) ([bdd4e7c](https://github.com/dallay/feedback/commit/bdd4e7c2172e501dc8d4d921df313e02bb594f50))
* **workspaces:** index workspace columns and split conflict checks ([#272](https://github.com/dallay/feedback/issues/272)) ([57a5132](https://github.com/dallay/feedback/commit/57a51328ed067793ba41093386a398e66dbfdde3))


### Code Refactoring

* **feedback:** extract shared status, category, and filter helpers ([#264](https://github.com/dallay/feedback/issues/264)) ([9b32273](https://github.com/dallay/feedback/commit/9b32273dafcea8c7d52a20304ab3cc2baf9c2639))
* remove unused laravel-rust starter stubs and modules ([#265](https://github.com/dallay/feedback/issues/265)) ([cf2d0f5](https://github.com/dallay/feedback/commit/cf2d0f524b04c7237a6051bf234492c07a3ef6e1))


### Continuous Integration

* **release-please:** scope GitHub App token permissions ([#261](https://github.com/dallay/feedback/issues/261)) ([01ad595](https://github.com/dallay/feedback/commit/01ad5957a32f41d421f78174f518a9fee9cfcdc3))


### Tests

* **e2e:** stabilize playwright waits and split monolithic specs ([#276](https://github.com/dallay/feedback/issues/276)) ([ac6f420](https://github.com/dallay/feedback/commit/ac6f420a746701b70629ee86390a2736c734a98f))


### Chores

* **deploy:** promote Margindrop v0.17.2 ([#260](https://github.com/dallay/feedback/issues/260)) ([b89fcce](https://github.com/dallay/feedback/commit/b89fcce0df52df1293bd70662e8cffefc55dab33))
* **deps:** update codecov/codecov-action digest to 84b9289 ([#254](https://github.com/dallay/feedback/issues/254)) ([95f6776](https://github.com/dallay/feedback/commit/95f6776f21377b15a8f1142aa87ebe21ad46d5ec))

## [0.17.2](https://github.com/dallay/feedback/compare/v0.17.1...v0.17.2) (2026-12-31)


### Documentation

* **deploy:** add scheduler checks and runbook contract test ([#252](https://github.com/dallay/feedback/issues/252)) ([f3cbbf7](https://github.com/dallay/feedback/commit/f3cbbf74fe7184bb308bbf33523fbe56112c8f0b))


### Chores

* **deploy:** promote Margindrop v0.17.0 ([#250](https://github.com/dallay/feedback/issues/250)) ([c72aa34](https://github.com/dallay/feedback/commit/c72aa34e313716eeee4c88046b6405e3d26fe869))

## [0.17.1](https://github.com/dallay/feedback/compare/v0.17.0...v0.17.1) (2026-12-31)


### Bug Fixes

* **attachments:** harden outbox RLS, deletion retry, and storage ([#251](https://github.com/dallay/feedback/issues/251)) ([d43709e](https://github.com/dallay/feedback/commit/d43709ed1472bd5a3948ff1b8506b1edf7f84ff3))


### Documentation

* sync invitation and workspace docs with CI drift check ([#253](https://github.com/dallay/feedback/issues/253)) ([e681450](https://github.com/dallay/feedback/commit/e681450a6bbd839bdf8f0e1441ba54efdeff0205))

## [0.17.0](https://github.com/dallay/feedback/compare/v0.16.1...v0.17.0) (2026-12-30)


### Features

* add searchable duplicate picker and show report IDs in inbox ([98eacea](https://github.com/dallay/feedback/commit/98eaceace48ca913e843ea4c327b5065c180c7c7))
* add searchable duplicate picker and show report IDs in inbox ([f755aa1](https://github.com/dallay/feedback/commit/f755aa126ca98d3f0d1e9aa4f4047f2495cb5fd8))
* **feedback:** add optional bug report screenshot attachments ([#238](https://github.com/dallay/feedback/issues/238)) ([31d7f83](https://github.com/dallay/feedback/commit/31d7f835058f1e1ebe6adec46e00954045de5797))
* **landing:** standardize Astro SEO artifacts ([5b68d4e](https://github.com/dallay/feedback/commit/5b68d4e39b6bfdb285cd3923bc3f05f1b87612cb))


### Bug Fixes

* **landing:** remediate domutils security advisories ([033d7cc](https://github.com/dallay/feedback/commit/033d7cc0606efe264602c9ca0495bd6848e56a4d))
* **security:** address 2026-12-25 security review findings ([#241](https://github.com/dallay/feedback/issues/241)) ([85dc1d4](https://github.com/dallay/feedback/commit/85dc1d4c693ac0e2baab7dda6bea0486f32c6b82))
* **widget:** improve keyboard focus and contrast ([#245](https://github.com/dallay/feedback/issues/245)) ([cac7b28](https://github.com/dallay/feedback/commit/cac7b28542ed7c7bc38be14c10037adefaf5ebd6))


### Performance

* add composite feedback indexes, exists check, and dashboard partial reloads ([#246](https://github.com/dallay/feedback/issues/246)) ([8f6c304](https://github.com/dallay/feedback/commit/8f6c304cd80484386d1cc0c8172de3af2c5460d4))
* use shared workspace row locks for child writes and non-locking settings reads ([08c3593](https://github.com/dallay/feedback/commit/08c3593d8c807fa94b3ff0c040e2b0442654337b))
* use shared workspace row locks for child writes and non-locking settings reads ([d531615](https://github.com/dallay/feedback/commit/d531615064868d8c0ce01ac0d8c4f7ebadf57639))
* **widget:** lazy-load widget iframe with dedicated bundle and cached config ([#244](https://github.com/dallay/feedback/issues/244)) ([ee38feb](https://github.com/dallay/feedback/commit/ee38feb3881868b02f28fccfdd7883ed360c6998))


### Continuous Integration

* enable Buildx GHA caching and Cargo cache mounts ([8c87046](https://github.com/dallay/feedback/commit/8c87046787773d8c2057202b65609de8a5d21f0e))
* enable Buildx GHA caching and Cargo cache mounts ([518d6d9](https://github.com/dallay/feedback/commit/518d6d9ce5d5576473f587375c79ff06bc553e7a))
* lint full e2e directory in CI and lefthook ([0902592](https://github.com/dallay/feedback/commit/0902592142722363b9756422f781cc1af6fa14c0))
* lint full e2e directory in CI and lefthook ([a352f93](https://github.com/dallay/feedback/commit/a352f93121ac07523978d871a3a1b970d12ce03c))
* support merge queue validation ([09e4e09](https://github.com/dallay/feedback/commit/09e4e0958f3914ed9120081fb1814c0edf1f0bf2))
* support merge queue validation ([185998d](https://github.com/dallay/feedback/commit/185998dc97487e8d91de08b93064949d18270db5))


### Chores

* **deps:** pin dependencies ([#229](https://github.com/dallay/feedback/issues/229)) ([e062d13](https://github.com/dallay/feedback/commit/e062d137bf8094ca5c7860d36b5717c9c52dd1fc))
* **deps:** update dependency laravel-vite-plugin to v3.2.2 ([#248](https://github.com/dallay/feedback/issues/248)) ([beb0e77](https://github.com/dallay/feedback/commit/beb0e77e89f50ef3d006a9e5b4fbc3d99cf31783))
* **deps:** update dependency minimatch to v11.0.18 ([8a14d6c](https://github.com/dallay/feedback/commit/8a14d6c28e5320e020974575020d044853e9e9b9))
* **deps:** update dependency minimatch to v11.0.25 [security] ([#249](https://github.com/dallay/feedback/issues/249)) ([1384de3](https://github.com/dallay/feedback/commit/1384de304b59cae5e0dcf16afbc5b430fe7194fd))
* **deps:** update dependency vite-plus to v1.12.0 [security] ([#247](https://github.com/dallay/feedback/issues/247)) ([23c7a0f](https://github.com/dallay/feedback/commit/23c7a0f6d9a33d643c8fae13a201cd06f5b5478c))
* **deps:** update dependency vue-tsc to v3.4.4 ([#228](https://github.com/dallay/feedback/issues/228)) ([c21e653](https://github.com/dallay/feedback/commit/c21e6534cc44a6fc5483afe22230b5cd52fb7dd5))
* **deps:** update github actions non-major ([5ad60a7](https://github.com/dallay/feedback/commit/5ad60a762a82df0567e3c113eb208c3f2fbfcbf3))
* **deps:** update github actions non-major ([9e9de20](https://github.com/dallay/feedback/commit/9e9de2089270a115e8b132707a7bdb3b69810af9))
* **deps:** update googleapis/release-please-action action to v5.0.3 ([bb7ee34](https://github.com/dallay/feedback/commit/bb7ee34870656c5405e5a60c8838d56663019854))
* **deps:** update rust crate tracing to v0.1.45 ([6c565d9](https://github.com/dallay/feedback/commit/6c565d9d15743ae2142444fc8f561986d310ae57))
* **deps:** update vite plus ([28463f5](https://github.com/dallay/feedback/commit/28463f5c57375eeca73be20f38a5db3f6112ec9a))

## [0.16.1](https://github.com/dallay/feedback/compare/v0.16.0...v0.16.1) (2026-12-21)


### Bug Fixes

* **landing:** use fixed paths for CSP verification ([b8a0151](https://github.com/dallay/feedback/commit/b8a0151104abf8a71a535990035adb1e42373fc5))
* **landing:** verify published CSP per route ([6e443f7](https://github.com/dallay/feedback/commit/6e443f72d477bc0b7625775432cf95a9fa6632a4))

## [0.16.0](https://github.com/dallay/feedback/compare/v0.15.0...v0.16.0) (2026-12-21)


### Features

* **widget:** let embedders opt into a roomier message field ([848d2d3](https://github.com/dallay/feedback/commit/848d2d3f5980c72d2115dcf00cf812f47bd3d7ba))


### Bug Fixes

* **landing:** distinguish waitlist submission errors ([a83fa36](https://github.com/dallay/feedback/commit/a83fa3692fee7aaa50979dcf07af71b0c55d8a65))
* **landing:** make waitlist success unmissable with inline validation ([f5c0f50](https://github.com/dallay/feedback/commit/f5c0f50c0bf669e62e7f33b460651c773e3799a4))
* **landing:** make waitlist success unmissable with inline validation ([7a81c1f](https://github.com/dallay/feedback/commit/7a81c1fdd479a0cf51b0535cfb80ad40cb11e53a))
* **landing:** reject waitlist emails with undotted domains ([0013f14](https://github.com/dallay/feedback/commit/0013f141814b32bb3cbeffb01c91d475a7956c97))


### Tests

* isolate demo seeder tests to sqlite ([6307bd3](https://github.com/dallay/feedback/commit/6307bd3181c2d5ae1dd0f95887e4dd5bf7774a3c))
* **widget:** use the real browser smoke host ([5c55139](https://github.com/dallay/feedback/commit/5c5513925a41778fdc5dc1ce4dfc5660dad9bb64))


### Chores

* **deploy:** promote Margindrop v0.15.0 ([da8239f](https://github.com/dallay/feedback/commit/da8239fe81fe5892eb376b5e0acbe3ae075631f8))
* **deploy:** promote Margindrop v0.15.0 ([29cb28e](https://github.com/dallay/feedback/commit/29cb28e64de452ad8286c1762a30bc034aa1711e))
* **deps:** update dependency @biomejs/biome to v2.6.11 ([82c57f0](https://github.com/dallay/feedback/commit/82c57f06994ae57ddb4a5389627615c6f3650511))
* **deps:** update dependency @biomejs/biome to v2.6.11 ([17eb0fe](https://github.com/dallay/feedback/commit/17eb0feb64e19d9aa2cf20b1710190902c59b2d6))
* **deps:** update dependency minimatch to v11.0.13 ([7a217bf](https://github.com/dallay/feedback/commit/7a217bf6482ccb7d89638fcbc88957e6f2538ae4))
* **deps:** update dependency minimatch to v11.0.13 ([49cf649](https://github.com/dallay/feedback/commit/49cf649488f952377659efea7c104e569b725adc))
* enable seeder tests and clarify threat model ([fe13cef](https://github.com/dallay/feedback/commit/fe13cef51f7a0ca7eb258c46e39c4a9c93d5d179))

## [0.15.0](https://github.com/dallay/feedback/compare/v0.14.0...v0.15.0) (2026-12-16)


### Features

* **workspaces:** give new invitees a personal workspace ([55e15ac](https://github.com/dallay/feedback/commit/55e15ac358bfac68d23c63f49bacc9fcb66fc255))
* **workspaces:** manage membership and close empty workspaces safely ([daba897](https://github.com/dallay/feedback/commit/daba897f861ff8f55234052fb11e90d7982a7773))
* **workspaces:** manage membership, recovery, and permanent deletion ([541944c](https://github.com/dallay/feedback/commit/541944cc12cb2631777d2ff8da3ebed7800ff86a))
* **workspaces:** provision a personal space for new invitees ([308cad3](https://github.com/dallay/feedback/commit/308cad398d2d75e0d6d5d06432261d58bea36a1a))


### Bug Fixes

* **workspaces:** label settings inputs explicitly ([19fde06](https://github.com/dallay/feedback/commit/19fde062477486917c390d4de7e7e59487a08cf0))


### Tests

* **workspaces:** preserve least-privilege membership reads ([d63957e](https://github.com/dallay/feedback/commit/d63957eafba31b6cf6d59c7469bb03c592bba333))


### Chores

* **deploy:** promote Margindrop v0.14.0 ([77d8126](https://github.com/dallay/feedback/commit/77d81267ee4907d99d38fa529308a5b68cf6fa68))
* **deploy:** promote Margindrop v0.14.0 ([07e2fb8](https://github.com/dallay/feedback/commit/07e2fb86fe396a91c07cbc5fbff777266c97fee7))

## [0.14.0](https://github.com/dallay/feedback/compare/v0.13.0...v0.14.0) (2026-12-16)


### Features

* **dev:** seed local demo data ([edbb70a](https://github.com/dallay/feedback/commit/edbb70a08a016d0b50b07b7af158b0fbdd0e83dc))
* **projects:** confirm high-impact configuration changes ([0e5fcbd](https://github.com/dallay/feedback/commit/0e5fcbdf05ce8ad98370d8e05c6abda9ecb71389))
* **projects:** open details from table rows ([db57364](https://github.com/dallay/feedback/commit/db5736468c743edcd13e036f23d360968512213d))


### Bug Fixes

* address PR review findings and webhook E2E ([b4c1fad](https://github.com/dallay/feedback/commit/b4c1fad697a7cf17f61e88ba5f249cce0f8eebf6))
* **architecture:** fail when required handlers are missing ([e1f1a02](https://github.com/dallay/feedback/commit/e1f1a023733f3e29c5df0f36cab7721079e48bc2))
* **ci:** restrict upgrade probes to the disposable app ([3772892](https://github.com/dallay/feedback/commit/37728927436e7ebb1febaaf493ead0b36c4935b3))
* **ci:** test mutations that leave parameters unused ([8796ff8](https://github.com/dallay/feedback/commit/8796ff826e9db51d9c36051ce856e9cf05e27f2d))
* **ci:** test mutations that leave parameters unused ([c64f08e](https://github.com/dallay/feedback/commit/c64f08e92b9e8ecd1ff1849e5fb5449dc8fe263c))
* **conventions:** clear the code scanning and Sonar findings ([9976392](https://github.com/dallay/feedback/commit/9976392900dc36157eb144a7429ea0b3fad5e52b))
* **conventions:** detect remote font hosts without a regular expression ([b2aaa27](https://github.com/dallay/feedback/commit/b2aaa279bbbece255f1d397210c9df5ef13c3280))
* **conventions:** keep the rules inside the scope their documents state ([c40e1f4](https://github.com/dallay/feedback/commit/c40e1f4f6012c0f2b0e88d36e6cfa4a51560332a))
* **dev:** satisfy strict clippy for local seeder ([cec6886](https://github.com/dallay/feedback/commit/cec6886387b89d8b902b068d9ede042ea73c130b))
* **seeder:** allow isolated PostgreSQL test databases ([da68cc1](https://github.com/dallay/feedback/commit/da68cc113a3d360aa0fc4e3c84e1fd8f9e8b4b35))


### Documentation

* **architecture:** add Feedback flow diagrams ([f168afb](https://github.com/dallay/feedback/commit/f168afb8f1d7b973f21ced2579dd229ef4b4c290))
* **architecture:** add Feedback flow diagrams ([fe15c7c](https://github.com/dallay/feedback/commit/fe15c7c06c44ba6b348f8996204027f317bcf02e))
* clarify opening interactive feedback diagrams ([31e30b4](https://github.com/dallay/feedback/commit/31e30b4ec21e95fd5dbd8f7ec1fac8eac985df78))
* keep feedback diagrams static ([fef4bb5](https://github.com/dallay/feedback/commit/fef4bb54bef84d2d5476d2a3ff59d1ab944e7704))
* **security:** add repository threat model ([867831a](https://github.com/dallay/feedback/commit/867831a8725cdd2aedd22b23e9b79ae335eb9581))


### Code Refactoring

* **webhooks:** enforce the application boundary ([39f39f5](https://github.com/dallay/feedback/commit/39f39f50dc5381ee77a9d67870fca007252a1995))


### Tests

* **architecture:** ignore non-code adapter mentions ([3d2d0db](https://github.com/dallay/feedback/commit/3d2d0db0c2bbeeaa2d6cc1884f279302139f4a09))
* **ci:** pilot mutation testing for feedback business rules ([130e6b6](https://github.com/dallay/feedback/commit/130e6b6876cd82d79fbd06b8d1addcb7d471dc4c))
* **conventions:** enforce documented UI and repository conventions ([aa4c6a8](https://github.com/dallay/feedback/commit/aa4c6a8051affb0af8d87e2a4c397b7838508662))
* **deploy:** rehearse upgrades with existing workspaces ([034ccca](https://github.com/dallay/feedback/commit/034ccca01b322ed37a5149a32142469e915a182a))
* **deploy:** rehearse upgrades with existing workspaces ([0ae81ed](https://github.com/dallay/feedback/commit/0ae81ed406ef730aef45ed3797a4d48bd9867202))


### Chores

* **conventions:** enforce documented rules with failing-fast checks ([b01d949](https://github.com/dallay/feedback/commit/b01d949b86945f1469ca136204276ec12fcac560))
* **deploy:** promote Margindrop v0.13.0 ([2a8f36c](https://github.com/dallay/feedback/commit/2a8f36cbfac6291ed8794b7f3868d921d9a11eb9))
* **deploy:** promote Margindrop v0.13.0 ([697b43f](https://github.com/dallay/feedback/commit/697b43f9633e3046e1f7e1413642e978671df7fe))
* **guardrails:** deny panics in production Rust and widen the boundary check ([c2946ed](https://github.com/dallay/feedback/commit/c2946ed425316369cb3339e48271b9d094b44c28))

## [0.13.0](https://github.com/dallay/feedback/compare/v0.12.0...v0.13.0) (2026-12-15)


### Features

* **feedback:** prioritize actions in report triage ([0703154](https://github.com/dallay/feedback/commit/07031544deaf18eb263d2cbe35cb2cfaaa74b7e6))
* **feedback:** prioritize actions in report triage ([baffd7f](https://github.com/dallay/feedback/commit/baffd7fc36cf71804d94e0d6c4d7553ad6c2a8bc))
* **workspaces:** streamline beta administration ([0da6ab0](https://github.com/dallay/feedback/commit/0da6ab0d58fa947ea0145dda24a97c91aceba56d))
* **workspaces:** streamline beta administration ([4acb50e](https://github.com/dallay/feedback/commit/4acb50e61704113cc53dbbc3d19965bcf739688a))


### Bug Fixes

* **waitlist:** restore the applied filter after a failed request ([d032088](https://github.com/dallay/feedback/commit/d032088072a33d43b4f5d82f6df9236cef29b561))


### Chores

* **deploy:** promote Margindrop v0.12.0 ([726e427](https://github.com/dallay/feedback/commit/726e427e4eb9dac6c4aa0088f706abd091b0aa01))
* **deploy:** promote Margindrop v0.12.0 ([d353ea5](https://github.com/dallay/feedback/commit/d353ea523fbf4be4b63e9b76658620263ca727f0))

## [0.12.0](https://github.com/dallay/feedback/compare/v0.11.0...v0.12.0) (2026-12-15)


### Features

* **projects:** organize project detail into tabs ([6816bbb](https://github.com/dallay/feedback/commit/6816bbbd280b11c06b1a584df701206b8cda0bdd))
* **projects:** organize project detail into tabs ([c6d3fb2](https://github.com/dallay/feedback/commit/c6d3fb24660e439562dadb65712fed1e51829438))


### Tests

* **projects:** isolate the mobile inbox fixture ([f671c40](https://github.com/dallay/feedback/commit/f671c4047658591bb0ba2602ea7f45938dae2c2d))


### Chores

* **deploy:** promote Margindrop v0.11.0 ([a3c540c](https://github.com/dallay/feedback/commit/a3c540ca1a453f81e0442cdeb6d811e195e556b0))
* **deploy:** promote Margindrop v0.11.0 ([080c13d](https://github.com/dallay/feedback/commit/080c13d5c4d57b37115b3200297a2c14e710c2ae))

## [0.11.0](https://github.com/dallay/feedback/compare/v0.10.0...v0.11.0) (2026-12-15)


### Features

* **app:** compact project management and mobile navigation ([3bd0519](https://github.com/dallay/feedback/commit/3bd05196552ca86c0170d12d9c69a9ccdd45efe2))
* **app:** show the running version in the account menu ([3cb5716](https://github.com/dallay/feedback/commit/3cb5716ebaf6de411e58c8ad129c3f9333e0a5cb))
* **app:** show the running version in the account menu ([6894634](https://github.com/dallay/feedback/commit/689463437085ff7d3135d8aa59c0a5033b39c2eb))
* **inbox:** put feedback ahead of analytics ([b801be3](https://github.com/dallay/feedback/commit/b801be35eb5f8f39ca6a64cfce09dee0277813f6))


### Bug Fixes

* **inbox:** label filters and isolate dashboard test evidence ([7a16548](https://github.com/dallay/feedback/commit/7a16548039091aaf572fc3eef11c4a2b7d8921f4))


### Tests

* **e2e:** open the project creation dialog in existing journeys ([b8942f3](https://github.com/dallay/feedback/commit/b8942f3089310dd5bfad17f375843ef449c522ff))


### Chores

* **deploy:** promote Margindrop v0.10.0 ([0d9fe53](https://github.com/dallay/feedback/commit/0d9fe53d1d1a55ae28eba8b72e835b1e9d13b299))
* **deploy:** promote Margindrop v0.10.0 ([aa13dfb](https://github.com/dallay/feedback/commit/aa13dfb5e1ebb13f71caad9fa1a4c04caf148385))
* secure local live preview hook ([945ccb4](https://github.com/dallay/feedback/commit/945ccb4fb7c64231f26acbbf87669b2f278d897d))
* secure local live preview hook ([5e88de3](https://github.com/dallay/feedback/commit/5e88de3dbfe15f526e177e818a241a8ea7481a3c))

## [0.10.0](https://github.com/dallay/feedback/compare/v0.9.0...v0.10.0) (2026-12-15)


### Features

* **beta:** add a private waitlist operations panel ([c00b7f7](https://github.com/dallay/feedback/commit/c00b7f75cb54a0a266c47cf390247e9abce9c7c0))
* **landing:** embed the beta waitlist independently ([6d61832](https://github.com/dallay/feedback/commit/6d618326cf9217e3588313039926285ab5b4aa17))
* **webmcp:** add safe registry and Origin Trial opt-in ([f1bea9c](https://github.com/dallay/feedback/commit/f1bea9c102b859525bcf02302c247dbffc410d13))
* **webmcp:** add tools for open feedback management ([9181ad5](https://github.com/dallay/feedback/commit/9181ad5d2b7650b25ad2b24be545e6c1abf2a4fb))
* **webmcp:** add tools for open feedback management ([5b86f14](https://github.com/dallay/feedback/commit/5b86f14719ca8a7ffe1d197df612d6f14c6399be))
* **webmcp:** enable authorized widget form filling ([e5916be](https://github.com/dallay/feedback/commit/e5916be5d2ae29bf3f43a03679ec8c79aa98f3ba))
* **webmcp:** expose authorized widget form filling ([db9df1a](https://github.com/dallay/feedback/commit/db9df1a475663eee1aaaef53c5f96bd14d0a17d7))
* **webmcp:** expose authorized widget form filling ([9bb98d2](https://github.com/dallay/feedback/commit/9bb98d222174f95123adcff9f4c498167f508555))
* **webmcp:** manage open feedback with private tools ([fdbafe5](https://github.com/dallay/feedback/commit/fdbafe5ecf6e4e44543a0e482bd22a713a838ae4))
* **widget:** verify feedback submissions with Turnstile ([3c05f5a](https://github.com/dallay/feedback/commit/3c05f5acf937b7a0cb9abe60b08f3859ede63b1c))
* **widget:** verify feedback submissions with Turnstile ([221107d](https://github.com/dallay/feedback/commit/221107db4ab43b53a92e0fdf77f4eaf7c1aaaf43))


### Bug Fixes

* **beta:** reconcile invitation retries and keep the latest search ([cd6af5b](https://github.com/dallay/feedback/commit/cd6af5bead606b85d2efa62b71ec5b953d628412))
* **landing:** separate the beta waitlist from site feedback ([cf47b29](https://github.com/dallay/feedback/commit/cf47b296f3eaa68a2d8b70ffcc71a894c7691d2e))
* **landing:** separate the beta waitlist from site feedback ([22de2e8](https://github.com/dallay/feedback/commit/22de2e86248faf7475c36023c099c226929bae55))
* **webmcp:** accept the abort signal in tool execution options ([c54528e](https://github.com/dallay/feedback/commit/c54528e062001623aa06f45ecde8d4fef3c9fd36))
* **widget:** preserve the verified submission during the challenge ([45601fd](https://github.com/dallay/feedback/commit/45601fda54d769f57382fb79ee5f62fb70d55361))
* **widget:** wait for Turnstile’s explicit initialization ([a1d794a](https://github.com/dallay/feedback/commit/a1d794a343fd22d81dcdeb15140a0b76a1530629))


### Documentation

* feature the Margindrop product demo ([723a46c](https://github.com/dallay/feedback/commit/723a46cbcd60e894dcf9c5c7ab9e9c7117245882))


### Code Refactoring

* **beta:** use named locale entries for waitlist messages ([93f8257](https://github.com/dallay/feedback/commit/93f825759a396c8973b262b36cadddba4d6dd327))


### Tests

* **webmcp:** cover registry and default-off trial in CI ([0aa0608](https://github.com/dallay/feedback/commit/0aa06081d7ae2dbf0357979dd44259a16b7f42c8))
* **webmcp:** isolate private E2E rate limit ([e4e5a81](https://github.com/dallay/feedback/commit/e4e5a8163c6eac61142d312fe40aef9b537e608e))
* **webmcp:** isolate private tool E2E coverage ([782be2d](https://github.com/dallay/feedback/commit/782be2d06deeaaa4fd06366bce9dcb4a08a83ab5))
* **webmcp:** verify tools in browser E2E ([4a2a244](https://github.com/dallay/feedback/commit/4a2a244266ee747d33c56f3792914ae880d1f3c1))
* **webmcp:** verify tools in native Chrome ([8fda532](https://github.com/dallay/feedback/commit/8fda5320ebdb7bd86411e13d8d2e18c13008cdfc))


### Chores

* **deploy:** promote Margindrop v0.9.0 ([3508f0a](https://github.com/dallay/feedback/commit/3508f0ac5deb49813f3ca6d5d338a80bbd01cae9))
* **deploy:** promote Margindrop v0.9.0 ([19a6bae](https://github.com/dallay/feedback/commit/19a6bae967a998a2eb096bddb480c0a88fd35d8d))
* **deps:** update dependency ubuntu to v26 ([04362c2](https://github.com/dallay/feedback/commit/04362c224d296df0e4e35ed5fbe5bcbc7caa6842))
* **deps:** update pnpm to v12.28.0 ([af2f93a](https://github.com/dallay/feedback/commit/af2f93a4f360d795ecd1afa684783426a46ed97a))

## [0.9.0](https://github.com/dallay/feedback/compare/v0.8.1...v0.9.0) (2026-12-15)


### Features

* **landing:** refresh Margindrop product landing ([443104c](https://github.com/dallay/feedback/commit/443104ce1b3e8a8dcf48e20f018961a16de0d620))


### Bug Fixes

* address Margindrop landing and quickstart review ([4afc353](https://github.com/dallay/feedback/commit/4afc353e389a794c144daa3473226da248eb3db7))
* **landing:** align homepage checks with current UI ([0fa3435](https://github.com/dallay/feedback/commit/0fa34357e9e0fe408afe8ac5db14b57115a6ccea))
* **landing:** harden beta, privacy and container setup ([8e86b6e](https://github.com/dallay/feedback/commit/8e86b6e454614352d42e6d3bfb22c5d0dc095cc8))
* **landing:** keep compact navigation within narrow viewports ([d00ae0c](https://github.com/dallay/feedback/commit/d00ae0cad70c85531444b2d33cd4e1c7f828ebc6))
* **landing:** restore beta waitlist client behavior ([8aaad96](https://github.com/dallay/feedback/commit/8aaad960e9cb64f6803ed01dd54e14474ba29171))


### Chores

* **deploy:** promote Margindrop v0.8.1 ([0fa2187](https://github.com/dallay/feedback/commit/0fa218742f56bf8fe35eecc29377870731b6ab47))
* **deploy:** promote Margindrop v0.8.1 ([263ef69](https://github.com/dallay/feedback/commit/263ef69410b437edbda333cf42016b4e42a4e621))

## [0.8.1](https://github.com/dallay/feedback/compare/v0.8.0...v0.8.1) (2026-12-15)


### Bug Fixes

* **release:** restrict OCI assembly to fixed artifact paths ([f277146](https://github.com/dallay/feedback/commit/f277146ed9f3f5b32474cbdef9cfcdc0515ce4e6))


### Continuous Integration

* **release:** build and smoke-test each architecture natively ([b9f0a3a](https://github.com/dallay/feedback/commit/b9f0a3a863141945efecf48016e70e5eec980ab0))
* **release:** build and smoke-test each architecture natively ([cc18d4a](https://github.com/dallay/feedback/commit/cc18d4aeb44db3ad3c16ce178745941149a92159))

## [0.8.0](https://github.com/dallay/feedback/compare/v0.7.0...v0.8.0) (2026-12-15)


### Features

* **landing:** collect private beta requests ([411be85](https://github.com/dallay/feedback/commit/411be85965ea75a4c36d3293e6e333559bb8d616))


### Bug Fixes

* **ci:** account for the Pages analytics beacon in deployment checks ([22daaca](https://github.com/dallay/feedback/commit/22daaca7bb7c93ae2855aa0364738fb474aa749e))
* **ci:** bind k6 clients with supported CLI option ([946941a](https://github.com/dallay/feedback/commit/946941a6d69add32e089eb5ce2c79a3c852adf98))
* **landing:** skip beta availability checks on static previews ([dfab11e](https://github.com/dallay/feedback/commit/dfab11ee03fcdfbe0603954dabd7a1ea783e4478))
* **projects:** remove unused HTTP workspace helpers ([b6c1885](https://github.com/dallay/feedback/commit/b6c18858b3b75dc6032eefaa758cafbbd993d94b))
* **release:** publish verified releases from main automatically ([62ce2b4](https://github.com/dallay/feedback/commit/62ce2b48f178b04081805f0dd107455b8715939a))
* **security:** isolate quotas and verify package transport ([1a5007a](https://github.com/dallay/feedback/commit/1a5007a94df3ca9e3a7323fdda5bd8a0a59705b4))
* **security:** throttle feedback actions per account ([a03cf68](https://github.com/dallay/feedback/commit/a03cf6899f30e3d48952c03632d4efe49727c422))


### Code Refactoring

* **feedback:** isolate dashboard inbox queries ([f569aee](https://github.com/dallay/feedback/commit/f569aee2b8e1bed10ad9f07c31772846b31c63fe))
* **feedback:** isolate dashboard inbox queries ([823dc19](https://github.com/dallay/feedback/commit/823dc190c20eae07421bcfa98371439b2dece50e))
* **feedback:** isolate duplicate grouping ([ebccf7d](https://github.com/dallay/feedback/commit/ebccf7d773961d5fa59b58be536d1c5b4e30932e))
* **feedback:** isolate inbox status transitions ([cf5339d](https://github.com/dallay/feedback/commit/cf5339dd1d13a020c06a3fd5dba723081982bb8c))
* **feedback:** isolate inbox status transitions ([df3b968](https://github.com/dallay/feedback/commit/df3b968971c1c566c88661feab8588964416ddfa))
* **feedback:** isolate notes and issue links ([7f33fcb](https://github.com/dallay/feedback/commit/7f33fcb761057e9f137c4b1f4cf1567fe7d62618))
* **feedback:** isolate private report detail reads ([3efdbd5](https://github.com/dallay/feedback/commit/3efdbd59ebca03d5cee511f2afc9bede6f11801a))
* **feedback:** isolate private report detail reads ([7b102f1](https://github.com/dallay/feedback/commit/7b102f13a583fb45887052cfff0d61af607791e4))
* **feedback:** isolate reply scheduling and dispatch ([e3a58d7](https://github.com/dallay/feedback/commit/e3a58d7af0c1edb1e3c5605760c43b9227878dff))
* **feedback:** isolate widget intake behind a port ([e98a2ae](https://github.com/dallay/feedback/commit/e98a2aee5344ef64a971acb29361303e87d11a2e))
* **projects:** isolate creation and origin writes ([ad2d2c2](https://github.com/dallay/feedback/commit/ad2d2c23225e667c4f745fd9cc897ce8fb309836))
* **projects:** isolate widget appearance writes ([f0d763e](https://github.com/dallay/feedback/commit/f0d763e8b1563f07eddac984bf1b0a3c49c3aa6e))
* **projects:** isolate workspace-scoped reads ([a4edd2e](https://github.com/dallay/feedback/commit/a4edd2efed9c180df5de9bca6e85e69adf20df9a))
* **projects:** isolate workspace-scoped reads ([0f236e0](https://github.com/dallay/feedback/commit/0f236e04df8ead08ab27395615ef9336386bdca6))
* **webhooks:** isolate admin writes and retries ([e6b8146](https://github.com/dallay/feedback/commit/e6b8146e7b65d3cc0f2a9e9d3ebc9e6a98a81031))
* **widget:** isolate public configuration and presence ([ca29a4d](https://github.com/dallay/feedback/commit/ca29a4d48099c7d251fcfe5c9fb0c69f4096bbf2))
* **workspaces:** isolate membership selection ([b57a1c9](https://github.com/dallay/feedback/commit/b57a1c9469c7576af6c0324a9f86c5416f7d8c3a))
* **workspaces:** isolate membership selection ([c9ecb51](https://github.com/dallay/feedback/commit/c9ecb510a8d7110f5b28c3fe0b3c756897702e40))


### Tests

* **auth:** cover login and session security controls ([accfb74](https://github.com/dallay/feedback/commit/accfb7441ad8034113aaa64a7b4e18644edda566))
* **ci:** benchmark synthetic widget submissions ([821a6bf](https://github.com/dallay/feedback/commit/821a6bf77db6f8315a51e26a0ca9ce41741520ae))
* **ci:** report throttle and persistence independently ([f4f6330](https://github.com/dallay/feedback/commit/f4f6330327e1ebbc7b636e0604159077d658376e))


### Chores

* **deploy:** promote Margindrop v0.6.0 ([034d2a8](https://github.com/dallay/feedback/commit/034d2a88188861dce27a9178e13ba123d89e1179))
* **deploy:** promote Margindrop v0.6.0 ([872b86d](https://github.com/dallay/feedback/commit/872b86d229320515c52747b97ee75373b062a83a))
* **deploy:** promote Margindrop v0.7.0 ([66458b2](https://github.com/dallay/feedback/commit/66458b249471cb38fa8f65bd0c33fd947d0834bb))
* **deploy:** promote Margindrop v0.7.0 ([7bd1876](https://github.com/dallay/feedback/commit/7bd1876c9656f97fbafcb524327fc01ee9500e45))
* **deps:** lock file maintenance ([033adfd](https://github.com/dallay/feedback/commit/033adfd4925b500ec6fa091b831fcd1945dfcc8d))
* **deps:** lock file maintenance ([2d94f5e](https://github.com/dallay/feedback/commit/2d94f5e7cea450e77b9624289ee4ea2704a6f2c7))
* **deps:** pin dependencies ([0f03c1a](https://github.com/dallay/feedback/commit/0f03c1a018542d67e571a1f3105c13468b712f1a))
* **deps:** pin dependency lefthook to v2.3.2 ([38678bb](https://github.com/dallay/feedback/commit/38678bbb76e0d98983526312b4fc036e556b1c56))
* **deps:** pin dependency lefthook to v2.3.2 ([cb10c1b](https://github.com/dallay/feedback/commit/cb10c1b3b49d05dcb70e3c4f108b8055df49ed79))
* **deps:** pin docker/dockerfile docker tag to 572cebb ([ac62aee](https://github.com/dallay/feedback/commit/ac62aeed114f655e9fab65c32522775a728cf419))
* **deps:** pin docker/dockerfile docker tag to 572cebb ([1c2a98a](https://github.com/dallay/feedback/commit/1c2a98ade80905e5ae20f7d960513aebb66c9ad2))
* **deps:** update dependency typescript to v6 ([0f3adc2](https://github.com/dallay/feedback/commit/0f3adc26324e02bd3a000ad902876a6a44062ad6))
* **deps:** update pnpm to v12.27.0 ([6fdfc1f](https://github.com/dallay/feedback/commit/6fdfc1f222c2eed1702b3cc4e5a1e9285901e8fa))
* **deps:** update pnpm to v12.27.0 ([15ba64c](https://github.com/dallay/feedback/commit/15ba64c37747eff757dce6f5dad74a9432712f0e))
* **deps:** update rust docker tag to v1.100 ([1e32ea4](https://github.com/dallay/feedback/commit/1e32ea46524ef1d47c4198861c9a02e3f217cfe0))
* **deps:** update rust docker tag to v1.100 ([0dab548](https://github.com/dallay/feedback/commit/0dab5485acf8a0f89b11f6c70909ea20a35f3da4))
* **security:** pin release inputs and publication refs ([b88f737](https://github.com/dallay/feedback/commit/b88f737bff914b8acc7c1a511faee94c2291e0c2))

## [0.7.0](https://github.com/dallay/feedback/compare/v0.6.0...v0.7.0) (2026-12-14)


### Features

* **landing:** publish the bilingual product changelog ([98b911e](https://github.com/dallay/feedback/commit/98b911e2032149b266431fdbd5d09b4f6b47a2ee))
* **landing:** publish the bilingual product changelog ([859d6ea](https://github.com/dallay/feedback/commit/859d6ea606041ef6cb203e97cc3859fea516da89))


### Bug Fixes

* **ci:** stabilize mobile landing and webhook smoke test ([a490576](https://github.com/dallay/feedback/commit/a490576a1f558c68e229ca6377f79d3d23f1b14d))
* **landing:** reserve stable rows for mobile navigation ([6295450](https://github.com/dallay/feedback/commit/629545090741c504b6de3aad3454c02107c432f7))
* **landing:** separate release and heading anchors ([3eb1dbe](https://github.com/dallay/feedback/commit/3eb1dbe394ed4bf7f88f69efe9c4933656871ca3))
* **renovate:** protect release promotion and runtime compatibility ([d5cf1bb](https://github.com/dallay/feedback/commit/d5cf1bba9f3d58f072beea0185402b202d110f6e))


### Chores

* **deps:** optimize Renovate dependency policy ([7317305](https://github.com/dallay/feedback/commit/7317305415f471c381e1e710a5663fe0ce300d98))
* **deps:** optimize Renovate dependency policy ([ce173eb](https://github.com/dallay/feedback/commit/ce173ebed2077c0b602be88bf3f4380b28910757))
* **deps:** update actions/download-artifact action to v8 ([fee1d9a](https://github.com/dallay/feedback/commit/fee1d9a2d93bcdb5a1041fd3c649ce2eaed4b0d8))
* **deps:** update actions/download-artifact action to v8 ([1a0de13](https://github.com/dallay/feedback/commit/1a0de131b121e0fb952181a8e1c8d792b612c7f8))
* **deps:** update dependency katex to v0.19.1 ([74f850c](https://github.com/dallay/feedback/commit/74f850cc0240536b7e9f32f00c8e18399c8bf00e))
* **deps:** update dependency minimatch to v11.0.12 ([77607fe](https://github.com/dallay/feedback/commit/77607feb7e1619734c19bd38be97dc18e2dae4c1))
* **deps:** update dependency vue-tsc to ~3.4.0 ([fdcd930](https://github.com/dallay/feedback/commit/fdcd930ce44192a0b9dc2aaf9c5aaf06b72a1f84))
* **deps:** update dependency vue-tsc to ~3.4.0 ([c634b6c](https://github.com/dallay/feedback/commit/c634b6ce6e07c07329bde1d97db02c20c8c4d203))

## [0.6.0](https://github.com/dallay/feedback/compare/v0.5.0...v0.6.0) (2026-12-14)


### Features

* add workspace and account sidebar menus ([a2db7db](https://github.com/dallay/feedback/commit/a2db7dbf09c98c21836dff33089535f818b9ca7a))
* restrict beta workspace provisioning to one account ([637026d](https://github.com/dallay/feedback/commit/637026df0ea8e74505ed9786a916f3ac834fbeed))
* restrict beta workspace provisioning to one account ([01295cd](https://github.com/dallay/feedback/commit/01295cdf047d45ab112ca5558c9406732298ba7d))


### Code Refactoring

* isolate workspace creation translations ([f945447](https://github.com/dallay/feedback/commit/f945447e5f7b53126f0925af81e66d9fe2452a78))


### Tests

* make beta operator fixture independent of database sequence ([822dd02](https://github.com/dallay/feedback/commit/822dd0203d6d8fbc90bb83f9905a693efa4dbd5b))


### Chores

* **deploy:** promote Margindrop v0.4.0 ([9078469](https://github.com/dallay/feedback/commit/907846996c3e32b808dfc1e75cd11775bc04c541))
* **deploy:** promote Margindrop v0.4.0 ([19219f4](https://github.com/dallay/feedback/commit/19219f43cf0f828653b10d0731ad083286d40003))
* **dev:** add local PostgreSQL Compose setup ([4526bab](https://github.com/dallay/feedback/commit/4526babbd625cfb5371c5168944e9e4555735107))

## [0.5.0](https://github.com/dallay/feedback/compare/v0.4.0...v0.5.0) (2026-12-14)


### Features

* **seo:** add Margindrop social previews ([786756f](https://github.com/dallay/feedback/commit/786756fae079b7b23cc7a5a036429a33be0f2e39))
* **seo:** add Margindrop social previews ([f77ac4b](https://github.com/dallay/feedback/commit/f77ac4b9930e0fd00c1b7db6926694e8a042b28f))


### Bug Fixes

* address widget and SQL quality findings ([1ad2dc3](https://github.com/dallay/feedback/commit/1ad2dc368381b9a16e0fd8672dbf5f2c423e6581))
* address widget and SQL quality findings ([6b33121](https://github.com/dallay/feedback/commit/6b33121636acbc4de41cb86c8ba72d7989377b95))
* **deploy:** recover and retire Margindrop image promotions ([7b20dde](https://github.com/dallay/feedback/commit/7b20dded1aec30f180a187b8332dfe8180d9b2d2))
* **deploy:** recover and retire Margindrop image promotions ([c99b1d2](https://github.com/dallay/feedback/commit/c99b1d2348f793485df57360e4c8ff8f4cd35b1d))
* **landing:** mejora la disposición responsiva de las acciones ([a60af89](https://github.com/dallay/feedback/commit/a60af895731171ac25ed3e1d3fe8922df3a90b21))
* **landing:** stack snippet actions on tablets ([5d117b6](https://github.com/dallay/feedback/commit/5d117b6bae539deea61b4a8502c72c8ddd4027d2))
* update vulnerable pnpm dependencies ([e2049e5](https://github.com/dallay/feedback/commit/e2049e58dec5b4a8bffed7788979465d9dd4d6d0))


### Documentation

* fix exact tag matching and peeled SHA selection in pinned-tag guidance ([491b51a](https://github.com/dallay/feedback/commit/491b51a3548c8a16d3785d7b954be14e25163ab5))


### Tests

* cover mixed Unicode version digits ([1bc50ef](https://github.com/dallay/feedback/commit/1bc50ef7139ee5eb7bf404f3fee4efdc70e9eb42))
* reject mixed ASCII and Arabic-Indic digits in promotion versions ([b07399c](https://github.com/dallay/feedback/commit/b07399cf262fb31e5b476128ea067713cb6809d9))


### Chores

* format repository and add pinned-tag skill ([b20cc7e](https://github.com/dallay/feedback/commit/b20cc7e9ecb2d9f1fd3b960e0660f8c4a1b38c08))

## [0.4.0](https://github.com/dallay/feedback/compare/v0.3.0...v0.4.0) (2026-12-14)


### Features

* **dashboard:** add workspace feedback metrics ([67dad97](https://github.com/dallay/feedback/commit/67dad9758dcfa15ec8cfe66a133395dd4be2f401))
* **dashboard:** add workspace feedback metrics ([9fddf18](https://github.com/dallay/feedback/commit/9fddf1808b1a506d4fe6016a40d17150b4f6bf58))
* **demo:** refresh showcase sites and embed setup ([b47617a](https://github.com/dallay/feedback/commit/b47617ad76094a9b5904ae699c4a0b2a9006b12c))
* **feedback:** agrupar reportes duplicados ([61ed617](https://github.com/dallay/feedback/commit/61ed6173cc11d04327022c48456dfedf5874ae5c))
* **landing:** state the self-hosted model, add trust section and copy button ([2665f13](https://github.com/dallay/feedback/commit/2665f1342896123205e95c3dc61be64f388c9a27))
* **landing:** state the self-hosted model, add trust section, and translate docs to English ([b880740](https://github.com/dallay/feedback/commit/b88074017b9366a7c4821c4614216e25bef67879))
* **observability:** add private Margindrop HTTP metrics ([9da90b5](https://github.com/dallay/feedback/commit/9da90b5ae01ce5113dbd65d965f1f96b0136ab77))
* **observability:** add private Margindrop HTTP metrics ([5d00032](https://github.com/dallay/feedback/commit/5d000322b33f790b6cd7cc7f19b01ce57d8eea0c))
* **owner-tour:** add guided onboarding to the owner app ([5aa5876](https://github.com/dallay/feedback/commit/5aa5876ee8eeda5609af6d4d27d363ec31e30b32))
* **tenancy:** add guarded invitation screens and mailbox delivery ([1d61b01](https://github.com/dallay/feedback/commit/1d61b013832782c8d60bc7205173b8b0361b75c1))
* **tenancy:** add guarded invitation screens and mailbox delivery ([63c2d1c](https://github.com/dallay/feedback/commit/63c2d1c3d88481f0db4a1ba2d8ca677471b8e6b6))
* **tenancy:** add inactive mailbox enrollment and invitation revocation ([86e5b56](https://github.com/dallay/feedback/commit/86e5b5629158c83ead61908803c2d7dea8821799))
* **tenancy:** add inactive mailbox enrollment and invitation revocation ([b201363](https://github.com/dallay/feedback/commit/b201363286093f7a00f832f22c45c456edb398cd))
* **tenancy:** add inactive workspace invitation core ([755c591](https://github.com/dallay/feedback/commit/755c5910bf90a8a9ffd9479a1a3f40e642fdf50d))
* **tenancy:** add inactive workspace invitation core ([27bbab3](https://github.com/dallay/feedback/commit/27bbab3b66773045de6c9cd9dc81e2896587618d))
* **tenancy:** add workspace membership foundation ([cb7f1c4](https://github.com/dallay/feedback/commit/cb7f1c456b43329b40ac14d3b862826d2fbb3a86))
* **tenancy:** add workspace membership foundation ([278b981](https://github.com/dallay/feedback/commit/278b981ce6a075c3f449c9261252a985b7b88548))
* **tenancy:** bind widget writes to PostgreSQL workspace transactions ([09ae2f4](https://github.com/dallay/feedback/commit/09ae2f481416b71bec247b84081061c2c0e8b20b))
* **tenancy:** bind widget writes to PostgreSQL workspace transactions ([674090a](https://github.com/dallay/feedback/commit/674090a5e1c5079b1e2eabbd46a94bf6fdb7ebf6))
* **tenancy:** label feedback records by workspace ([8185082](https://github.com/dallay/feedback/commit/8185082c13d8f00d03bd04e2dcc3d04a5b3f09d0))
* **tenancy:** scope private feedback writes to PostgreSQL transactions ([ccc3e3c](https://github.com/dallay/feedback/commit/ccc3e3ccb3c210d80658278f06df0f169d5bd2f1))
* **tenancy:** scope private inbox reads to PostgreSQL transactions ([03bdbc8](https://github.com/dallay/feedback/commit/03bdbc8c83d3ed45283603ef8f6b035e3f3c0f00))
* **tenancy:** scope private projects and feedback by workspace ([da531e4](https://github.com/dallay/feedback/commit/da531e455efa81c1ded439b65dc61c259c936b8b))
* **tenancy:** scope private projects and feedback by workspace ([f83bdde](https://github.com/dallay/feedback/commit/f83bdde0a3ce9dcf45bc481543d93e6f12ae8ef1))
* **tenancy:** scope private projects and origins to PostgreSQL transactions ([5b31b49](https://github.com/dallay/feedback/commit/5b31b49b47e2832ce70eb96ca8637a505b23126e))
* **tenancy:** scope private projects and origins to PostgreSQL transactions ([d6115f1](https://github.com/dallay/feedback/commit/d6115f1dc569d5ced47e7152b9a270a775d1858f))
* **tenancy:** scope reply worker PostgreSQL transactions ([70ff1a0](https://github.com/dallay/feedback/commit/70ff1a01abf4b6a39f2570210b0d223dd406c719))
* **tenancy:** scope widget writes and reply jobs ([ae90c07](https://github.com/dallay/feedback/commit/ae90c0711c5d8174fe15caf37b6ff3cd2da483ac))
* **tenancy:** select workspace explicitly in private routes ([fb2d685](https://github.com/dallay/feedback/commit/fb2d685a6210d8e871429ad25d0db41939b334a1))
* **webhooks:** add signed project event delivery ([d97975f](https://github.com/dallay/feedback/commit/d97975fbf56f14cfbe0f3151be21eddfd371506c))
* **webhooks:** add signed project event delivery ([b3b3456](https://github.com/dallay/feedback/commit/b3b345621ebf1beff68812c78556e48a640d6ac0))
* **webhooks:** añade entrega firmada de eventos por proyecto ([111cf9b](https://github.com/dallay/feedback/commit/111cf9b1438d3cd483ceceae6d144dd8b45999c5))
* **webhooks:** deliver signed project events ([8aff2e2](https://github.com/dallay/feedback/commit/8aff2e229f962789a373250917dddcb7c81b0b2c))
* **widget:** add optional reproduction context ([9d8856c](https://github.com/dallay/feedback/commit/9d8856c42155fa0b014195df72d99f8d89588501))


### Bug Fixes

* centraliza el id de feedback del ensayo ([d9a5df1](https://github.com/dallay/feedback/commit/d9a5df1769545d6aa86ec55dce455d01606c2ce1))
* **ci:** checkout protected main in release workflow ([9871e11](https://github.com/dallay/feedback/commit/9871e1179a978b5f056c2eeb15ec6d960e5a54ed))
* **ci:** generate disposable database password ([d44c2a8](https://github.com/dallay/feedback/commit/d44c2a8b5b62aef3c843570d9e681756ebaa4ed0))
* **ci:** isolate rehearsal migration database endpoints ([7cd19f7](https://github.com/dallay/feedback/commit/7cd19f7f4ddeed101b4f542ea58eab939a736acd))
* **ci:** resolve formatting and CodeQL checks ([dc4a967](https://github.com/dallay/feedback/commit/dc4a96783246d92d99d5c0dbdaf7bda92080d283))
* corrige checks de calidad de webhooks ([672a2f7](https://github.com/dallay/feedback/commit/672a2f7153526e3358cd1fcb8889f4bc3e96b81b))
* **dashboard:** pair translations and label period controls natively ([6cc62f7](https://github.com/dallay/feedback/commit/6cc62f7555941c1861d6280624dd6961e1211681))
* elimina duplicados restantes de ensayo SQL ([17035ca](https://github.com/dallay/feedback/commit/17035ca7d2faf6e7306d6893222327e3f7e37720))
* **invitations:** address Sonar title, status and translation findings ([6935918](https://github.com/dallay/feedback/commit/693591858c104a0d13b7861d898b82e642b78f3f))
* **invitations:** deliver mailbox invitations from the database worker ([245e77d](https://github.com/dallay/feedback/commit/245e77d7412e33f7cec4268d0284a73012822ce0))
* **landing:** verify demo privacy with analytics enabled ([1712691](https://github.com/dallay/feedback/commit/171269114551a8aa09728a15165b45644f09391c))
* **landing:** verify demo privacy with analytics enabled ([7fe26dc](https://github.com/dallay/feedback/commit/7fe26dc10a6bcbfb2b5fc0ad0460796071960c66))
* **quality:** address SonarCloud findings ([3cde9d6](https://github.com/dallay/feedback/commit/3cde9d6ab7e492fdab3c9dd4e87006843f5efa45))
* recupera entregas de webhooks sin trabajo en cola, pagina los fallos y limita la clave de firma a su proyecto ([80b7a15](https://github.com/dallay/feedback/commit/80b7a15bc11332a0b12f19fa467374613caefe84))
* sync webhook filters and clarify DNS endpoint requirements ([a3c3782](https://github.com/dallay/feedback/commit/a3c3782ab79a3a7b495a6cabfdf78428c127250d))
* **tenancy:** compare persisted reply lease timestamps ([198405f](https://github.com/dallay/feedback/commit/198405f48f7bb57b2b362e80ea6f5077b2165696))
* **tenancy:** scope public widget bootstrap to its project ([b9cfdc5](https://github.com/dallay/feedback/commit/b9cfdc5d7279c8da9bf28e6536b335b22dd46fbc))
* **webhooks:** address PR review feedback ([68600e2](https://github.com/dallay/feedback/commit/68600e247e0f7510bd74e85ccc9d6ad105d2c54f))
* **widget:** report page paths only from validated route templates ([cdb84ef](https://github.com/dallay/feedback/commit/cdb84ef41db6e982bf8ff356807433ef2beae390))


### Documentation

* preserve markdown lint and ADR updates ([5d86dd0](https://github.com/dallay/feedback/commit/5d86dd00d218e2e49c8f7018e920c214c3741f9f))


### Code Refactoring

* **feedback:** introduce hexagonal reply delivery ([094f06f](https://github.com/dallay/feedback/commit/094f06fa4639f6a3ad8b304d6b343b82480e71d2))
* **widget:** remove duplicated reproduction context code ([f4425aa](https://github.com/dallay/feedback/commit/f4425aa8886f926ecc8bbf2676d8bd9a378d94bd))


### Tests

* **e2e:** disambiguate context preview locator ([1419bb4](https://github.com/dallay/feedback/commit/1419bb4f4ea4331aa1454acca65637616eef9a10))
* **e2e:** reuse auth state per worker ([fb5d909](https://github.com/dallay/feedback/commit/fb5d9098820688351d7079276c7accd3d7fabb81))
* **tenancy:** exercise private HTTP under a restricted PostgreSQL role ([135bcbf](https://github.com/dallay/feedback/commit/135bcbfd5aa3df69fb9d9b3661ccddac5ba6fe3b))
* **tenancy:** exercise reply queue under a restricted PostgreSQL role ([4a98315](https://github.com/dallay/feedback/commit/4a98315c51367a6cb864f66039922aa7cc9f3969))
* **tenancy:** rehearse postgres row isolation ([6456495](https://github.com/dallay/feedback/commit/6456495fd0f08d1e19807a47153d3c0c548f8180))


### Chores

* align CI, deployment, and project configuration ([bbeb390](https://github.com/dallay/feedback/commit/bbeb3907c9fc1df1b59b7112581a49906fd95f44))
* Delete .agents/rpi/plan/tasks directory ([2520cd9](https://github.com/dallay/feedback/commit/2520cd9e653761744a99c0170822467197f15f78))
* **deps:** migrate frontend projects to pnpm ([7d06c50](https://github.com/dallay/feedback/commit/7d06c506830d9eaa11c39310953b0d16b082e9c4))
* **deps:** update googleapis/release-please-action action to v5.0.2 ([8f36472](https://github.com/dallay/feedback/commit/8f36472565dfe50231f5acca0cf6f78f2b98b660))
* **deps:** update googleapis/release-please-action action to v5.0.2 ([2b965f8](https://github.com/dallay/feedback/commit/2b965f8fe10efcf222ad567136ad1e3411c0ac30))
* **deps:** update postgres:18-alpine docker digest to 160c9d7 ([2dbca1d](https://github.com/dallay/feedback/commit/2dbca1da1a9766384a4696b3409f2c79205fdb83))
* **deps:** update postgres:18-alpine docker digest to 160c9d7 ([43a9556](https://github.com/dallay/feedback/commit/43a9556420d3830471cd34aaa0ff9dc27ba78c20))
* **docs:** add Markdown linting and architecture decision records ([16536a3](https://github.com/dallay/feedback/commit/16536a3dd4edea1a5311f978f2461cd9b103211e))
* **format:** isolate landing formatter config ([f104ed6](https://github.com/dallay/feedback/commit/f104ed60bb0abe8883e205ec27cf96cd61093245))
* **rust:** document safety practices and enforce safe code and audits ([ad058fb](https://github.com/dallay/feedback/commit/ad058fba25386a9d5a8a542498c5d024ea7aa7f7))
* **rust:** rename Rust skill directory ([69c5bc0](https://github.com/dallay/feedback/commit/69c5bc08e57ad1b879d68063289754ce1a4e1092))
* sync Rust safety checks with main ([5861be3](https://github.com/dallay/feedback/commit/5861be352159744e519bcc922881ef3c0e63ab8d))
* **sync:** incorporate latest main workspace updates ([8dd7053](https://github.com/dallay/feedback/commit/8dd705303f5b3288c98bfb012450e997222fbf57))

## [0.3.0](https://github.com/dallay/feedback/compare/v0.2.0...v0.3.0) (2026-12-13)

### Features

* **landing:** integrate Ahrefs Web Analytics
  ([8e967c3](https://github.com/dallay/feedback/commit/8e967c3acc53268465df1565f62fef221e6d2fc7))
* **landing:** integrate Ahrefs Web Analytics
  ([ffa4333](https://github.com/dallay/feedback/commit/ffa4333eb2e7eb52380424bb94be078083fea27f))
* **ui:** redesign owner dashboard inbox
  ([c7d381a](https://github.com/dallay/feedback/commit/c7d381aca435d2a9d26fac25a56e139199e784a0))
* **ui:** redesign owner dashboard inbox
  ([082afa9](https://github.com/dallay/feedback/commit/082afa9060425115e1a67063576f613c0de62333))
* **ux:** improve widget and owner onboarding
  ([d9138f2](https://github.com/dallay/feedback/commit/d9138f232837b5588091caae15af198526b3be05))
* **ux:** mejora el widget y el onboarding
  ([45af72b](https://github.com/dallay/feedback/commit/45af72b0f7a3b05fff2cbd2b322b40fc111b1d7b))

### Bug Fixes

* **ui:** address Sonar quality gate findings
  ([ef80ea6](https://github.com/dallay/feedback/commit/ef80ea6f15e7eab3dae725ff3d6d449227527a63))
* **ui:** handle long project names and inbox rows
  ([dd8093e](https://github.com/dallay/feedback/commit/dd8093ef25fb5769ffc9c8f733b02c3d190bde5a))
* **ui:** render accessible table headers
  ([9ae5b1e](https://github.com/dallay/feedback/commit/9ae5b1ee6c4966c0b4e129e4f5dfc542372c7419))
* **ui:** wrap long project names in project cards and feedback details
  ([06ea56e](https://github.com/dallay/feedback/commit/06ea56e0c28f0e50d2d0ea4a3fe2ab08a927d540))
* **ux:** address SonarCloud findings
  ([382d340](https://github.com/dallay/feedback/commit/382d340f19c801514edd3f77d11104b5fae698d2))

### Code Refactoring

* **landing:** use Astro typed environment schema
  ([6ef7c44](https://github.com/dallay/feedback/commit/6ef7c4454ba6ea38ba2ac9cae50284c3c6808cc1))
* **test:** reduce relay test duplication
  ([e5ef59c](https://github.com/dallay/feedback/commit/e5ef59c3abcc0aca0f15cfc26298f8693117747e))

### Continuous Integration

* **deploy:** propose signed production image promotions
  ([10c71e6](https://github.com/dallay/feedback/commit/10c71e6bd0b2b102e61b19844f10e56d63cb5d1c))
* **deploy:** use standard required interpolation for secret names
  ([f30ba90](https://github.com/dallay/feedback/commit/f30ba90e15e3b694742063964e829d07381374ac))
* **deploy:** version the private Margindrop stack
  ([af75d53](https://github.com/dallay/feedback/commit/af75d53e3f91476680e899ca986a81f4c8f72f8c))
* **deploy:** version the private Margindrop stack
  ([83cbc4f](https://github.com/dallay/feedback/commit/83cbc4fd518ba338c28e3e6d52da7951341389a2))

## [0.2.0](https://github.com/dallay/feedback/compare/v0.1.0...v0.2.0) (2026-12-12)

### Features

* **branding:** add Margindrop icons and app manifest
  ([b0a472a](https://github.com/dallay/feedback/commit/b0a472a0de7063fcb1cb1a4eaa09df3a2719d511))
* **landing:** enable live Margindrop feedback
  ([9b05b5c](https://github.com/dallay/feedback/commit/9b05b5c9cfa4f6b7452b59aff449b907bc1b6346))
* **landing:** enable live Margindrop feedback
  ([89cbf2b](https://github.com/dallay/feedback/commit/89cbf2b14faf39f94ff9f39f45423d86d9fe35a0))

### Bug Fixes

* **landing:** configure the widget example at runtime
  ([37077e7](https://github.com/dallay/feedback/commit/37077e78f1bff82c840cd082d555dd423face275))
* **landing:** prevent feedback launcher style flash
  ([e8295c1](https://github.com/dallay/feedback/commit/e8295c1b67f337fff8798c435ab7cbb002659292))
* **landing:** prevent feedback launcher style flash
  ([5d2dddc](https://github.com/dallay/feedback/commit/5d2dddc4d8a2a5c549d57ad03c0a7004ee175592))
* **release:** stop pinning the initial version
  ([44da64f](https://github.com/dallay/feedback/commit/44da64f188e4a5b29ea4d32d3727a7de1cef70a6))

### Continuous Integration

* **landing:** deploy Margindrop to Cloudflare Pages
  ([dcfad5b](https://github.com/dallay/feedback/commit/dcfad5b07f0f58c31f35e448bd9b53a2f7e817cb))
* **landing:** deploy verified Astro artifacts to Cloudflare Pages
  ([af002a8](https://github.com/dallay/feedback/commit/af002a82753c22a88499fa5b26d1d584e746e6de))

### Chores

* **main:** release 0.1.0
  ([4e43a12](https://github.com/dallay/feedback/commit/4e43a12186ca0dd6b80eb883b33433074bed8af2))
* **main:** release 0.1.0
  ([6e30149](https://github.com/dallay/feedback/commit/6e3014936f774255a9363b3befb0047d537341fc))

## [0.1.0](https://github.com/dallay/feedback/compare/v0.1.0...v0.1.0) (2026-12-12)

### Features

* **container:** add versioned image release pipeline
  ([5c0b188](https://github.com/dallay/feedback/commit/5c0b1882d9d7a3916ad293b0fe4552a4fec7fa00))
* **container:** add versioned image release pipeline
  ([67b3389](https://github.com/dallay/feedback/commit/67b3389df1ba4b47f318aa19a3d24239ce7f0bb6))
* **demo:** add widget showcase gallery
  ([150403f](https://github.com/dallay/feedback/commit/150403f207c018e11b09531d4924c7dd27870dbd))
* **demo:** refine feedback widget showcase
  ([118c4b8](https://github.com/dallay/feedback/commit/118c4b89e5adf1d56e8e8889d3ca002d7e8d62ea))
* **demo:** refresh showcase gallery and examples
  ([82db6d2](https://github.com/dallay/feedback/commit/82db6d28a7cefa549ed4dab9b92a57b6d214b0ef))
* **feedback:** add categories and close widget after submit
  ([0c1f675](https://github.com/dallay/feedback/commit/0c1f675ce05b69206f822b5d31846c8b3f2210bd))
* **inbox:** add searchable pagination
  ([6aa6b9c](https://github.com/dallay/feedback/commit/6aa6b9c4660ca34484360768ffa0f29ac7cf679a))
* initialize feedback system
  ([b734cb2](https://github.com/dallay/feedback/commit/b734cb22a83925751bee821e55f43579364e7f08))
* **landing:** build Margindrop marketing preview in Astro
  ([e10bfaa](https://github.com/dallay/feedback/commit/e10bfaa6c83eddb3f4f7b776b90b9b9b4931f38c))
* **mail:** add idempotent reply delivery
  ([94bcc17](https://github.com/dallay/feedback/commit/94bcc179891494018a554f567cffd065f0c41b4c))
* **replies:** add consent-gated reply endpoint
  ([f557b43](https://github.com/dallay/feedback/commit/f557b43de337765a573c660989c87110e9b84cff))
* **replies:** add owner preview and send flow
  ([5b13d31](https://github.com/dallay/feedback/commit/5b13d317803758593befe45bddcf10c4d2244fbd))
* **triage:** add private feedback notes
  ([817b6a0](https://github.com/dallay/feedback/commit/817b6a028b82ac06883c0ef03bd0cfcb376c5f8d))
* **triage:** link existing issue trackers
  ([2680f58](https://github.com/dallay/feedback/commit/2680f5859669d49ae5f38cd9b07a3b4c0417d1f7))
* **triage:** record feedback status history
  ([67a7716](https://github.com/dallay/feedback/commit/67a771694b8085f30e5bd66b6898cf9df0e0e22c))
* **widget:** add project appearance customization
  ([d832dc6](https://github.com/dallay/feedback/commit/d832dc60569ea175b45d5d821bfbbc3b275d5e5d))
* **widget:** record reply consent
  ([edde6ba](https://github.com/dallay/feedback/commit/edde6bab685118a39cbb52235f79e9474dd0f76a))

### Bug Fixes

* **a11y:** label triage and consent fields
  ([e26db0a](https://github.com/dallay/feedback/commit/e26db0af24ce8292e1d009f5594ce0257b588b9b))
* **a11y:** use linked consent label
  ([2dd8318](https://github.com/dallay/feedback/commit/2dd831890d6a07209fa6096919a457e6b56c6acd))
* **ci:** cover Vue and trim vulnerable tooling
  ([ddfa407](https://github.com/dallay/feedback/commit/ddfa4076c7532d0834065f826fbe40af6ba96c76))
* **ci:** isolate release workflow and report smoke statuses
  ([3f79e0c](https://github.com/dallay/feedback/commit/3f79e0ce3179bf88f0a69fe4624a74780e0bc85f))
* **ci:** run the lockfile-installed Playwright binary
  ([e401ed3](https://github.com/dallay/feedback/commit/e401ed34558d66cdadadb27549e2729f92f3c80c))
* **ci:** wait for release commit CI and pin latest image tags by digest
  ([ce0d27e](https://github.com/dallay/feedback/commit/ce0d27ecaed8369fc6283444128c1c55c2b69287))
* **container:** send browser accept header in smoke test
  ([228d82b](https://github.com/dallay/feedback/commit/228d82b921a1b3cf8b694c4f2f29b76bf542e306))
* **container:** validate image and serialize release promotion
  ([697bf2a](https://github.com/dallay/feedback/commit/697bf2a78e9233f7fa4f2b248d24cdb7583a6367))
* **feedback:** enforce consent and avoid ambiguous reply retries
  ([ca9dbee](https://github.com/dallay/feedback/commit/ca9dbee6a51db46404d875a48d0c0640abbb3980))
* **feedback:** make status history and replies reliable
  ([62adfa0](https://github.com/dallay/feedback/commit/62adfa0fbfd2e52ab8ebbbf6cd53ae5f7717f5b1))
* **release:** address CodeRabbit review feedback
  ([1831a30](https://github.com/dallay/feedback/commit/1831a30656a633d4771a62bd5415de0ce9bbdf20))
* **replies:** clear SonarCloud findings
  ([02a2046](https://github.com/dallay/feedback/commit/02a2046238bf71f6eb61ab6fcbb4bca9e9cf3c66))
* **test:** prepare SQLite directory in fresh checkouts
  ([5733d80](https://github.com/dallay/feedback/commit/5733d80f94de05e0ecc5052a020ef3197628fd5d))
* **widget:** complete appearance relay handshake
  ([276a638](https://github.com/dallay/feedback/commit/276a63853a1be4a21722b83751aface781ff5a08))

### Documentation

* **ci:** record Sonar and Codecov verification
  ([bb0a31f](https://github.com/dallay/feedback/commit/bb0a31f8f16c79c8a3c8ab625159beb06a96f718))
* **rpi:** record container CI validation
  ([7db59bd](https://github.com/dallay/feedback/commit/7db59bd822755fc993fb3ce031639d8c45e91a1b))
* **rpi:** record resolved PR status
  ([2ea39b8](https://github.com/dallay/feedback/commit/2ea39b83ac5c8de041b0f25f72c7de6d572732b7))
* **rpi:** record resolved PR status
  ([ab83c87](https://github.com/dallay/feedback/commit/ab83c872641807563c80b608892ce56cef076e11))

### Continuous Integration

* add PostgreSQL and widget Playwright smoke tests
  ([61543a6](https://github.com/dallay/feedback/commit/61543a6ad6d2b9a8c0b1827c32c83e3235c175d2))
* harden workflow and publish coverage reports
  ([1fd2116](https://github.com/dallay/feedback/commit/1fd21163e20564d83853e4bd1a8ac573838ab178))
* **landing:** enforce Biome, axe and Lighthouse checks
  ([b0240bf](https://github.com/dallay/feedback/commit/b0240bfba788ec6a4bdf5dd2531208a59c883089))
* **landing:** enforce Biome, axe and Lighthouse checks
  ([ac02f2f](https://github.com/dallay/feedback/commit/ac02f2f22572a5070379f610244cade11dd064bc))

### Tests

* **container:** align login smoke host with app URL
  ([14953f5](https://github.com/dallay/feedback/commit/14953f59f3da335cf0141f3a29495c23e5a2329a))
* **container:** expand login smoke diagnostics
  ([2f59376](https://github.com/dallay/feedback/commit/2f59376987fda29de34826270b7552e402966b0d))
* **container:** report login smoke response on failure
  ([a9aea01](https://github.com/dallay/feedback/commit/a9aea01ae9bcb1de99f9df354af322d515f949d6))
* **landing:** add Astro CI and viewport evidence
  ([dc11fcc](https://github.com/dallay/feedback/commit/dc11fcc4484348575c2afec3f65682f058bc0b10))

### Chores

* **demo:** clarify gallery content and mobile layout
  ([737582b](https://github.com/dallay/feedback/commit/737582b581d097464846a7e071542b890dd8efda))
* **demo:** polish showcase copy and navigation
  ([636420f](https://github.com/dallay/feedback/commit/636420f9690e6d701114dc2d53dfc8dac97a900a))
* **demo:** refine gallery navigation
  ([837a343](https://github.com/dallay/feedback/commit/837a34387b42d0c525886331349eb4b20042fcff))
* **deps:** tune Renovate update policy
  ([2209453](https://github.com/dallay/feedback/commit/220945371c59ada359df319a2f918809fdcdfd39))
* **deps:** update dependency @types/node to v22.20.8
  ([f5e110b](https://github.com/dallay/feedback/commit/f5e110b943d7be0977d3d4fd61abf6f6a9b52140))
* **deps:** update taiki-e/install-action digest to 6b1983e
  ([8753cc0](https://github.com/dallay/feedback/commit/8753cc0ff65fcadc2e3c0aa4614ba10525367b64))
* **dev:** add just recipes and Lefthook hooks
  ([0c0412f](https://github.com/dallay/feedback/commit/0c0412f32e64147ccb1e271f602e8b2b511f9704))
* **release:** set initial version to 0.1.0
  ([877df6f](https://github.com/dallay/feedback/commit/877df6f79a08decf62fd3fe6b51d1cd68f788cfe))
* **release:** set initial version to 0.1.0
  ([14637f3](https://github.com/dallay/feedback/commit/14637f3d216e9596cc95acb48351612a5938c409))
* update frontend dependencies and lockfile
  ([7c5b82c](https://github.com/dallay/feedback/commit/7c5b82c29d5d7fbd557539635c24faed110852f2))
* update frontend dependencies and lockfile
  ([96412fd](https://github.com/dallay/feedback/commit/96412fdbb9fceb44c006f17b243186dbaf2bf8a9))
