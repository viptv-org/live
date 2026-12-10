# live

VIPTV live TV: free channel sources, guide (EPG) aggregation and channel
matching. A Rust workspace; [AGENTS.md](AGENTS.md) has the crates and checks.

- [PLAN.md](PLAN.md): what to build first, repository shape, how it plugs
  into the backend and app, risks.
- [docs/research/guide-coverage.md](docs/research/guide-coverage.md): how
  much guide coverage public XMLTV can add to the owner's channels.
- [docs/research/guide-sources.md](docs/research/guide-sources.md): public
  guide sources and the matching rules.
- [docs/research/fast-services.md](docs/research/fast-services.md): free
  ad-supported live services.
- [docs/research/logos-metadata.md](docs/research/logos-metadata.md): logos,
  networks, affiliates and markets.

Never commit provider hosts, credentials, stream URLs or a user's channel
list; aggregate numbers only.
