# Manter o Electronic Patient Record

> Tradução automática, não revista por nenhum falante. Se divergir do `SKILL.md` em inglês, vale o inglês. Os comandos, os caminhos, os nomes das definições e o código ficam em inglês em todas as línguas.
> Descrição: fluxo de trabalho de um responsável de manutenção especialista do repositório do Electronic Patient Record (emparelhador em Rust, serviço Axum/axa sobre PostgreSQL 18, interface SvelteKit 3, esqueletos em Swift e Kotlin, especificações, registo de perigos de segurança clínica, governação, lançamentos). Utilize ao alterar código, especificações, tasks.md, migrações, CI ou traduções, ao rever uma alteração, ao preparar um lançamento ou ao escolher o próximo item do backlog. Para executar ou utilizar o produto, consulte electronic-patient-record-skill.

Leia o `AGENTS.md` da raiz e, depois, o `AGENTS.md` e o `spec/index.md` de cada projeto que tocar, antes de editar. Se
esta competência discordar de um ficheiro, vale o ficheiro, e a competência tem de ser corrigida. Esqueleto pré-lançamento, **não para uso clínico**:
nunca afirme conformidade, certificação ou validação clínica. Uma nota mais antiga sobre trabalhar no repositório é
`electronic-patient-record-skill/` na raiz do repositório (com `references/`). A competência do utilizador é
`skills/electronic-patient-record-skill/`.

## Mapa

| Onde | O quê |
|---|---|
| `electronic-patient-record-service-with-rust/` | workspace; `electronic-patient-record-domain/` contém as regras puras (não pode depender do serviço, de sqlx, axum, axa nem tokio); `src/routes.rs` `TABLE` controla cada rota; `migrations/*.sql` (sem ficheiros down) |
| `electronic-patient-record-matcher-with-rust/` | o DTO de identidade `Patient` e o motor de emparelhamento |
| `electronic-patient-record-ui-with-svelte/` | SvelteKit 3, backend-for-frontend, Vitest e Playwright |
| `...-mobile-app-with-swift/`, `...-with-kotlin/` | esqueletos (`spec/mobile-apps`) |
| `spec/` | especificação numerada das entidades (`01`-`19`) mais pastas por tema; a especificação das entidades prevalece no contrato entre projetos |
| `plan.md`, `tasks.md`, `spec/16-open-questions.md` | pesquisa, backlog oficial (prefixos de ID como `AS-`, `QA-`, `RF-`, `MP-`), perguntas ao responsável |
| `governance/`, `operations/`, `agents/`, `scripts/` | registo de perigos e registos, guias de operação, regras partilhadas dos agentes, verificações e geradores |

## Regras de trabalho

1. **Especificação primeiro**: um commit traz uma edição da especificação, uma do código e uma dos testes (`agents/spec-driven-development.md`,
   `spec/18-change-control.md`). O silêncio da especificação cabe ao responsável de manutenção decidir; escreva a decisão na especificação.
2. **Um item, um commit, um push**, e depois veja o CI. Adicione à área de preparação ficheiros nomeados, nunca `git add -A`.
3. **Diga com clareza o que não foi construído nem verificado** em cada entrada do `CHANGELOG.md` (da raiz e do projeto). Nunca enfraqueça uma proteção ou
   um teste de recenseamento para ficar verde.
4. **Risco clínico**: se uma alteração puder mudar o que um clínico vê, decide, assina ou recebe como alerta (em caso de dúvida, presuma
   que sim), atualize `governance/clinical-safety/hazard-log.csv` no mesmo commit (edite com o módulo csv). Um PR
   `clinical-impact` sem isso falha no CI. **Nunca defina um perigo como `accepted` ou `closed`**: só o Clinical Safety
   Officer o faz.
5. Nunca afrouxe uma recusa do emparelhador, nunca adicione um caminho de eliminação de dados clínicos e nunca mostre um valor em falta como zero.
6. As traduções são escritas por máquina até serem revistas; nunca afirme que uma foi revista.
7. Podman, nunca Docker, nas instruções, nos scripts e no CI (`Containerfile`, `.containerignore`; `.dockerignore` é uma ligação simbólica, mantenha-a).

## Armadilhas

- Nunca adicione `/api/v1`: o versionamento é o cabeçalho `Accepts-version`.
- Um novo ponto de acesso precisa de uma linha em `TABLE` em `src/routes.rs`; escolha o recurso e a ação com cuidado, não alargue um papel em
  `policy.rs`. Um handler que carrega um registo chama `policy::evaluate`, cumpre as obrigações dele e audita (`audit::append`).
- Nenhuma migração pode adicionar um caminho de eliminação; `audit_events` tem acionadores que recusam UPDATE, DELETE e TRUNCATE.
- O binário precisa da entrada explícita `[[bin]]` no `Cargo.toml` do serviço. O `axum-test` tem de coincidir com a cópia do `axa`.
- SvelteKit 3: declare as variáveis de ambiente em `src/env.ts` com `defineEnvVars` e leia de `$app/env/private`; utilize diretivas `style:`,
  nunca `style=""` inline (CSP). O TypeScript 7 estraga o `svelte-kit sync` com o SvelteKit 3.1.
- A aritmética verificada é uma regra (`spec/rust-checked-arithmetic`, `scripts/check-checked-arithmetic.py`).
- Chame os serviços locais com curl em `127.0.0.1`, não em `localhost`.

## Verificações

`sh scripts/ci-local.sh --fast` executa as verificações sem base de dados; `--full` executa todas, com uma tabela de resultados
(`spec/local-ci.md`). `sh scripts/install-hooks.sh` uma vez por clone instala `.githooks/pre-commit` e `pre-push`. À mão:

```sh
# matcher and service
cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --workspace
# database tests (override busy ports)
TEST_DB_PORT=5543 TEST_REDIS_PORT=6390 podman compose -f electronic-patient-record-service-with-rust/compose.test.yaml up -d --wait
# UI
cd electronic-patient-record-ui-with-svelte && pnpm run lint && pnpm run check && pnpm run check:tests && pnpm exec vitest run && PW_PORT=4183 CI=true pnpm exec playwright test
# docs and generated files, from the root
python3 scripts/check-links.py . && sh scripts/generate-status.sh --check && python3 scripts/generate-llms.py --check && python3 scripts/generate-schema-map.py --check
make test-coverage        # cargo-llvm-cov; floors: matcher 95 percent, service 50 percent of lines
```

Regenere depois da edição correspondente: `sh scripts/generate-status.sh` (testes adicionados, tarefas assinaladas),
`python3 scripts/generate-llms.py` (documentos adicionados ou movidos), `generate-schema-map.py` (migração adiciona uma tabela),
`generate-requirements-trace.py` (requisito funcional ou `governance/requirements-trace.csv`), `generate-measures.py`
(perigo adicionado ou `measures.csv` alterado). Arranque o serviço a sério quando alterar rotas ou migrações.

## CI e lançamentos

- `.github/workflows/ci.yml`: os jobs incluem matcher, api, api-db, fhir-validator, msrv, deny, ui, docs, performance,
  hazard-log, hazard-signoff, container, coverage, codeql, pnpm-audit, secrets, mobile-swift, mobile-kotlin; `ci-ok` agrega-os.
- Um lançamento é uma tag `vX.Y.Z` (`.github/workflows/release.yml`): verifica se a tag é igual à versão do crate da API
  (o emparelhador e a interface têm versões independentes), envia uma imagem para o GHCR e gera SBOMs CycloneDX. As notas vêm do
  `CHANGELOG.md` (`scripts/release-notes.sh`). O projeto está antes da 1.0 e pode alterar a API entre versões secundárias.
- Atualize `rust-toolchain.toml` e os comentários de versão em conjunto; uma atualização de dependência é um commit com as suas verificações.
  Confirme `gh run list` no commit etiquetado antes de criar a etiqueta; nunca mova nem reutilize uma tag.

## Governação e gestão do trabalho

Um único responsável de manutenção (`GOVERNANCE.md`, `MAINTAINERS.md`): a especificação decide; o responsável decide nos silêncios; a IA
não faz merge, não decide questões da especificação e não enfraquece testes (`AI_STATEMENT.md`). Escolha de `tasks.md`, assinale um item só com
o que foi entregue e o que não foi; a pesquisa vai para `plan.md`; as lições para `spec/lessons/`. Segurança: `SECURITY.md`; privacidade:
`governance/dpia.md`, `personal-data-inventory.csv`. Antes de dizer "concluído", diga quais as verificações que executou, quais não
(CI, conjunto de testes da base de dados, Playwright, compilações móveis) e o que a alteração não consegue mostrar. Não faça push nem crie etiquetas, a menos que lho peçam.

## Outras línguas

Esta competência também está escrita em mais 20 línguas, em `locales/<locale>.md` junto a este ficheiro: `ar-001 bn-001 cy-001 da-001 de-001 es-001 fr-001 hi-001 id-001 it-001 ja-001 ko-001 nl-001 pt-001 pt-pt ru-001 sv-001 sw-001 ur-001 vi-001 zh-001 zh-tw`.
Uma localização regional lê o ficheiro `-001` da sua língua (`es-mx` lê `es-001`), exceto `pt-pt` e `zh-tw`, que têm o seu próprio. Se a pessoa lhe escrever numa delas, leia também esse ficheiro. As traduções são **automáticas e não foram revistas** por um falante; este texto em inglês vale onde houver diferença. Os comandos, os caminhos, os nomes das definições e o código ficam em inglês em todas as línguas.
