# A post-quantum migration plan for a hospital that deploys this software (PQ-9)

A draft, written 2026-12-14, for the security officer of an organisation that runs this service. It applies [the
guidance](index.md) to [what this project does](project.md) and to [the inventory](../../governance/crypto-inventory.csv),
and says, for each use of cryptography, whose move it is. **No security officer or cryptographer has read it** (the task's
acceptance), and it is not a claim that anything is quantum-safe. The dates are those the guidance cites; check them
against the sources before planning on them.

## What to plan against

Pick the row that binds you (OQ-PQ1, open; the guidance's [policy table](index.md#common-claims-checked) has the detail):

| If you are | Dates | Source |
| --- | --- | --- |
| In the United Kingdom | inventory and plan by 2028; the highest-priority moves by 2031; all by 2035 | [NCSC25] in the guidance |
| In the European Union | start by the end of 2026; high-risk uses by the end of 2030; as many as possible by 2035, as recommendations to Member States; your country's plan decides | [EU] in the guidance |
| A US federal agency, or a contractor once the rule is made | 2030, 2031, 2035 | [EO14412], [IR8547] in the guidance |

The order matters more than the year: **key exchange first**, because traffic recorded today can be read once a machine
exists; signatures later, because a forged signature needs the machine at the time.

## Whose move each one is

"Ours" is this project's code; "yours" is the deploying organisation's; "theirs" is another supplier's. The state is as of
2026-12-14 (see [project.md](project.md)).

| Inventory row | What | Whose | State | Your action |
| --- | --- | --- | --- | --- |
| CR-10 | Browser to the UI, through your proxy | **Yours** (proxy), ours (UI server's outbound) | Node offers the hybrid outbound; the proxy is not known | Offer `X25519MLKEM768` at the proxy; measure each hop |
| CR-03 | Service to PostgreSQL | Ours (offers it) and **yours** (the server) | The service offers the hybrid first | Set `ssl_groups = 'X25519MLKEM768:X25519:prime256v1'` on PostgreSQL with OpenSSL 3.5 or later, and `sslmode=verify-full` |
| CR-01 | HL7 feed in | Ours (listener) and **theirs** (each sender) | Hybrid for a sender that offers it; counted (M-18) | Ask each sender for TLS 1.3 with the hybrid offered; watch `epr_mllp_tls_classical_total` fall to zero |
| CR-02 | Sign-in key fetches | Ours and **yours** (Keycloak's TLS) | Offered first; counted (M-18) | Put Keycloak behind TLS that offers the hybrid; watch `epr_outbound_tls_classical_total` stay at zero |
| CR-13 | Data at rest and backups | **Yours** | Not known | Find how disk and backup keys are wrapped; RSA or elliptic-curve wrapping is a move **now** |
| CR-14 | Export files at rest | Ours | AES-256-GCM: not at risk from a quantum computer; the key's custody is yours | Keep the key out of any RSA or elliptic-curve wrapping |
| — | SSH, VPN, remote administration | **Yours** | Not ours | Use a release of OpenSSH whose default key exchange is post-quantum, and a VPN that offers it |
| CR-04, CR-05 | Sign-in tokens (PASETO, Keycloak) | Ours and **theirs** (Keycloak) | Classical signatures; a token of ML-DSA size was tested through the proxy, UI and service (PQ-7) | Later: when Keycloak and the verifiers support ML-DSA (PQ-8). Short-lived tokens lose nothing by waiting |
| — | Certificates and your internal authority | **Yours** | Not ours | Plan long-lived roots early; ask your authority for its date |
| CR-12 | Commit and release signing | Ours | Classical | Verify releases as today; watch PQ-10 |
| CR-06, CR-07, CR-09, CR-11 | Audit chain, digests, random values, UI session encryption | Ours | Symmetric or hash: not at risk | None |
| CR-08 | PostgreSQL password sign-in | Ours and yours | Hash-based; carried inside TLS | None beyond CR-03 |

## The plan, in three steps

1. **Find and measure** (by your first date).
   - Copy the inventory's rows into your risk register, and add your own: proxy, backups, SSH, VPN, network devices,
     other suppliers.
   - Measure what each connection really negotiates, hop by hop, with the `openssl s_client` command in the guidance.
   - Decide how long each kind of record must stay secret. A health record usually outlives every date above, which puts
     its traffic and backups first.
2. **Key exchange on everything that carries records** (by your middle date).
   - Proxy, database, HL7 senders, Keycloak, and backups' key wrapping.
   - Roll out a hop at a time, with a way back. A larger first message can meet old equipment that drops it (hazard
     H-084). The service has **no setting that turns the hybrid off**: going back means the previous build, so try each
     change on a test system first.
   - Keep a classical group for old peers, unless your plan says to refuse them (OQ-PQ3). Refusing is your decision and
     would be a setting.
3. **Signatures** (by your last date).
   - Tokens, certificates and signing, as each supplier ships support. Nothing here is lost by waiting for short-lived
     signatures; long-lived roots and anything signed to last need planning earlier.

## What to ask each supplier

1. Which of your connections offer `X25519MLKEM768` today, and which library and version provide it?
2. If not today, by when, and is it on by default?
3. Can it be turned off without a new release, if a peer breaks?
4. Are any fields, headers, cookies or columns sized for today's signatures and keys?
5. How are your stored keys wrapped, and by what?
6. Do you count connections that fall back to a classical group?
7. When will your signatures (tokens, certificates, firmware, updates) move, and how will old and new verify side by
   side?

This project's own answers are [project.md](project.md) and the inventory.

## Not done, not verified

- No security officer or cryptographer has read it: the task stays open until one has.
- No deployment was measured. Every "yours" row is a reading of what a deployment usually holds, not of any real one.
- The dates were not read again for this page: they are the guidance's, read 2026-11-25. The EU roadmap's own PDF was
  not read.
- The OpenSSH advice repeats the guidance's source [OPENSSH]; no version was checked for this page.
