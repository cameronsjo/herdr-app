# Auto-merge for Claude PRs

Cloud Claude sessions can't merge or turn on auto-merge themselves. The `auto-merge` job in `.github/workflows/fork-sync-paths.yml` does it for them, so a reviewed Claude PR merges itself once CI passes.

## How a session uses it

1. Open the PR from a `claude/*` branch as a draft.
2. Review it at its head and get CI green.
3. Mark it ready for review. The job turns on auto-merge (a merge commit), and GitHub merges once the required checks pass.
4. A push after that, a fix or a merge of master, turns the PR back into a draft and auto-merge off. Review the new head, then mark it ready again.

A PR that touches protected paths (`scripts/fork/**`, `.github/**`, agent configuration; see `docs/fork/weekly-sync.md` § Trust) fails `sync-paths`, so this job never runs for it. Cameron merges those with the admin bypass.

A PR opened ready, not as a draft, gets auto-merge at once. Open drafts.

## Why a token, not the job's own

A merge enabled under the workflow's job token is pushed by GitHub Actions, and GitHub starts no workflows from such a push. Master's CI and the Mac build would not run. So the job acts with Cameron's own token, kept in an environment only `master` may deploy to. The job runs from `pull_request_target` (master's copy, nothing checked out), so no PR branch can read it.

## Setting it up (Cameron, once)

1. **Make the token.** GitHub → Settings → Developer settings → Fine-grained tokens → Generate new token. Repository access: only `cameronsjo/herdr-app`. Permissions: Contents read and write, Pull requests read and write. Pick an expiry and note it.
2. **Make the environment and add the secret.** Run, pasting the token when asked:

   ```bash
   gh api -X PUT repos/cameronsjo/herdr-app/environments/auto-merge --input - <<'JSON'
   {"deployment_branch_policy": {"protected_branches": false, "custom_branch_policies": true}}
   JSON
   gh api -X POST repos/cameronsjo/herdr-app/environments/auto-merge/deployment-branch-policies -f name=master -f type=branch
   gh secret set AUTO_MERGE_TOKEN --env auto-merge -R cameronsjo/herdr-app
   ```

3. **Check it.** The next Claude PR marked ready shows "auto-merge on" in the `auto-merge` job's log, and the PR shows auto-merge enabled.

When the token expires, the job fails its GraphQL call and the PR waits for a person. Make a new token and run the `gh secret set` line again.
