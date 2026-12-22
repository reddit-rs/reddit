# @rddt/cli

A thin JavaScript launcher for the native [reddit](https://github.com/reddit-rs/reddit)
offline archiver. No Rust installation or runtime binary download is required.

![Terminal session: archive a subreddit, then update it](https://raw.githubusercontent.com/reddit-rs/reddit/main/docs/assets/terminal.svg)

```sh
npx @rddt/cli pics --offline --cookies cookies.txt
# Or install the launcher globally:
npm install -g @rddt/cli
reddit --help
```

| Requirement | Supported                                              |
| ----------- | ------------------------------------------------------ |
| Node.js     | 22+                                                    |
| macOS       | 14+, x64 and arm64                                     |
| Linux       | glibc 2.35+, x64 and arm64; for musl/Alpine use Docker |
| Windows     | x64 and arm64                                          |

The matching native package is installed as an optional dependency. Do not use
`--omit=optional`. Arguments, standard input/output, and exit status are passed
through to the binary. No shell is used to interpret arguments.

Keep cookie exports private. See the project's [usage guide](https://github.com/reddit-rs/reddit/blob/main/docs/usage.md)
for options and authentication.

MIT OR Apache-2.0. Not affiliated with Reddit, Inc.
