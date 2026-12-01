# Contributing to Mergewatch

Thanks for helping improve Mergewatch. Bug reports, ideas, and pull requests
are all welcome. By taking part, you agree to follow the
[code of conduct](CODE_OF_CONDUCT.md).

## Report a bug or suggest a feature

To report a bug or suggest a feature, open an
[issue](https://github.com/Osaidk/MergeWatch/issues/new/choose) and choose a
template. For a bug, include your operating system, whether you use
github.com or GitHub Enterprise Server, and the steps that show the problem.

To report a security problem, don't open an issue. Follow the
[security policy](SECURITY.md) instead.

## Set up the project

To build Mergewatch, you need Node.js 20 or later, Rust, and the system
packages Tauri needs. For details, see [Requirements](README.md#requirements).

To install the dependencies and start the app, run these commands:

```bash
npm install
npm run dev
```

## Make a change

To make a change, follow these steps:

1. Fork the repository, and create a branch for your change.
2. Make the change. Keep each pull request to one fix or feature.
3. To check your change, run the tests:

   ```bash
   npm test
   ```

4. If you changed how the app behaves, update the README to match.
5. Open a pull request, and fill in the template.

## Style

- **Code:** Match the style of the code around your change. Add a test for a
  fix or a feature when you can.
- **Writing:** The README, comments, and the app's text follow the
  [Google developer documentation style guide](https://developers.google.com/style):
  short sentences, active voice, and sentence-case headings.
- **Commits:** Write the subject as a short imperative sentence, such as
  "Add a Branches view", and explain why in the body.

## Privacy

Mergewatch reads your GitHub data, so keep real data out of the repository.
Use made-up names, repositories, and messages in tests, examples, and
screenshots.
