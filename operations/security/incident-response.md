# When the project itself is attacked: incident response

**NOT FOR CLINICAL USE.** No production deployment exists. This runbook is for an incident **in the project**: its
source, its maintainer's accounts and keys, its dependencies and its releases. It has **never been followed**; the
commands marked *tried* were run once on 2026-12-11 with no incident, to see that they work.

It is not a deployer's incident plan. A hospital that runs this software has its own, and its own duties to report:
under the NIS2 directive, an early warning within 24 hours, a notification within 72 hours and a final report within a
month (Article 23(4), as read in [the NIS2 answers](../../spec/adoption/nis2-supplier-answers.md)). **This project
promises no time**: there is one maintainer and no on-call. What a deployer can count on is an advisory, and this page
says what it will contain.

The policy this serves is [security policy, section 8](../../docs/security/policy.md); how to report a vulnerability
is in [`SECURITY.md`](../../SECURITY.md); a release that is merely broken, not hostile, is
[when a release is bad](../release/bad-release.md).

## Who acts

The **security owner** is the maintainer ([security policy, section 2](../../docs/security/policy.md)). There is no
deputy. If the maintainer's own account is the thing compromised, nobody else can act on GitHub for this project;
that is recorded here as a gap, not solved.

## For every incident

1. **Write the time down** (UTC) and start a private note: what was seen, by whom, when. Add to it as you go. The
   advisory and the changelog entry are written from it.
2. **Contain first**, then look. The playbooks below say how for each kind.
3. **Find what it reached.** The two questions are always: which commits, and which releases.
4. **Fix and release**, or withdraw what cannot be fixed.
5. **Tell people**: a GitHub security advisory, saying what happened, from when to when, which versions and images are
   affected by digest, what a deployer should do, and what is not yet known. Then the changelog.
6. **Clinical harm:** if a deployer could have been shown a wrong record, or had a record changed, by the affected
   versions, say so in the advisory's first paragraph and raise a hazard for the Clinical Safety Officer
   ([hazard log](../../governance/clinical-safety/hazard-log.csv)). Do not set its status.
7. **Within a month**, review the security policy and this page, and record what was changed.

## Playbook 1: a secret is committed

*Signs:* the `secrets` job in CI fails; a secret scanner or a person reports a token, key or password in the history.

1. **Revoke the secret where it was issued, now.** Removing it from the repository does not help: it has been cloned
   and mirrored. Rewriting history is not the fix and is not done.
2. Find every place it is, redacted (*tried*: 938 commits, no leaks, 4 seconds):

   ```sh
   gitleaks git --redact --no-banner --exit-code 1 .
   ```

3. Look at what the secret could reach between the commit's time and the revocation, in the logs of the service it
   belonged to.
4. Commit the removal. If the finding is a false one, list it with its reason in `.gitleaksignore`; never to get a
   green run.
5. An integration token of the service itself reads `epr_<id>_<secret>`: a clinical administrator of the deployment
   it belongs to revokes it there (`api_tokens_store.rs`), and its use is in that deployment's audit trail.

## Playbook 2: the maintainer's account, signing key or machine is compromised

*Signs:* a commit, tag, release or setting the maintainer did not make; a sign-in alert; a lost device.

1. From a machine you trust: change the GitHub password, sign out every session, remove unknown SSH keys, personal
   access tokens and authorised applications, and check the second factor. Do the same on the mirrors (GitLab,
   CodeFloe, Codeberg) and on crates.io, where an API token can publish the matcher.
2. Remove the signing key from the account, so that GitHub stops showing its signatures as verified, and make a new
   one. Take the old key out of your allowed-signers file with the date it stopped being trusted.
3. List the commits since the last moment you are sure of that are not signed by a key you trust (*tried* on the last
   200 commits; over the whole history it takes about a minute):

   ```sh
   git log --format='%G? %h %ad %s' --date=short <last good commit>..origin/main | grep -v '^G'
   ```

   `G` is a good signature from a key in your allowed-signers file. **Signing is not complete in this repository**:
   on 2026-12-11, 70 of 935 commits were not `G` (69 unsigned, from 2026-10-31 to 2026-12-02, and one whose signature
   could not be checked), and nothing refuses an unsigned commit: `main` has no protection rule and the repository
   no ruleset (read from GitHub the same day). So an unsigned commit is not proof of an attacker,
   and each one in the range must be read.
4. Compare the mirrors with GitHub: the same commit at the head of `main` on each
   (`git ls-remote <remote> refs/heads/main`, *tried*). A mirror that differs was pushed to separately.
5. Check the tags and releases made in the range, as in playbook 4, and the repository's settings: collaborators,
   deploy keys, webhooks, Actions secrets, branch rules, and whether private vulnerability reporting is still on.
6. Revert what was not yours with new commits (history is not rewritten on `main`), then release.

## Playbook 3: a dependency is malicious or hijacked

*Signs:* an advisory (RustSec, GitHub, npm); `cargo deny` or the `pnpm audit` job fails; an update that changes far
more than its notes say.

1. Find where it is. For a Rust crate, in each of the service's and the matcher's directories; for an npm package, in
   the interface's:

   ```sh
   cargo tree --locked -i <crate>
   pnpm why <package>
   ```

2. Find when it came in: `git log -S'<name> <version>' -- '*Cargo.lock' '*pnpm-lock.yaml'`. Every release built after
   that commit carries it. The release's SBOMs say the same for each release without a build.
3. Pin back to the last good version, or remove the dependency, and say why in `deny.toml` or the lock file's commit.
   The interface's install already refuses a package newer than its cooldown and runs no install scripts
   ([security policy, section 5](../../docs/security/policy.md)); say in the note whether that held.
4. Decide what the code could do where it ran: a build-time dependency ran on the maintainer's machine and in CI, with
   whatever those could reach (then playbook 2 as well); a run-time one ran in every deployment.
5. Release, and write the advisory with the affected versions.

## Playbook 4: a release is not what its tag says

*Signs:* an image or a tag that the release workflow did not make; a digest that differs from the release's notes; a
tag that moved.

1. Check the image against its provenance (*not tried*: no release has been made by the current workflow):

   ```sh
   gh attestation verify oci://ghcr.io/electronic-patient-record/electronic-patient-record@sha256:<digest> \
     --repo electronic-patient-record/electronic-patient-record
   ```

   It passes only for an image built by this repository's workflow. Check the tag's commit too:
   `git verify-commit <tag>^{commit}` (*tried* on `main`).
2. If it fails: delete the image version from the package's page on GitHub and delete the release, saying so in the
   advisory, because a deployer who pinned that digest will find it gone. A deployer should run by digest
   ([when a release is bad](../release/bad-release.md)), so a moved tag does not move them.
3. A version of the matcher on crates.io cannot be deleted. Yank it, which stops new builds choosing it and leaves
   existing lock files working, and publish a fixed version (*not tried*):

   ```sh
   cargo yank --version <version> electronic-patient-record-matcher
   ```

4. Find how it was published: then playbook 2.

## Playbook 5: a vulnerability is being exploited

*Signs:* a report under [`SECURITY.md`](../../SECURITY.md) that says it is in use, or a deployer's own incident.

1. The disclosure policy's dates no longer hold: "a vulnerability being exploited may need less" than 90 days. Publish
   a mitigation a deployer can apply today (a setting, a route to block at the proxy) before the fix, if there is one.
2. Rate it with CVSS v4.0, raised to at least high where the harm could be clinical.
3. Fix on a private fork of the advisory, release, publish the advisory, request a CVE.
4. A deployer in the European Union may have to report within 24 hours of becoming aware. Tell the reporter and any
   deployer you know of what you know as you learn it, and do not wait for the fix to say that there is a problem.

## What a deployer is told, and how

- One place: the repository's **security advisories**. `SECURITY.md` section 5 says how to hear of one. There is no
  mailing list and no list of deployers, so nobody is written to directly unless they reported the problem.
- The advisory names: the versions and image digests affected; whether patient data could have been read or changed;
  what to do now; what to look for in the audit trail (`GET /api/audit`, and `GET /api/audit/verify` for the trail
  itself); what is not yet known; when it will be updated.

## Not done

- Never followed, and no exercise has been held.
- No deputy, no on-call, no promised time.
- No rule refuses an unsigned commit or tag, and signing is not complete (playbook 2; task CQ-69).
- Publishing a practice advisory, to see that watchers are told, is the maintainer's to do (task NA-17).
- Whether a law makes this project report anything itself was not settled: the Cyber Resilience Act's reporting
  article was not read in detail ([what was read](../../spec/adoption/cyber-resilience-act.md)).
- The mirrors are compared by hand; nothing alerts when one differs.
