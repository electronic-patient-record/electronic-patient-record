# Utilizar o Electronic Patient Record

> Tradução automática, não revista por nenhum falante. Se divergir do `SKILL.md` em inglês, vale o inglês. Os comandos, os caminhos, os nomes das definições e o código ficam em inglês em todas as línguas.
> Descrição: como instalar, executar e utilizar o Electronic Patient Record, um processo clínico eletrónico de código aberto, só de acrescento e auditado, com FHIR R4, emparelhamento explicável da identidade do utente, uma API em Rust e uma interface clínica em SvelteKit. Utilize quando alguém quiser arrancar a API ou a interface, experimentar o emparelhador, chamar a API REST, ler o que está e o que não está construído, ou diagnosticar um problema de arranque ou de início de sessão. É uma estrutura inicial anterior à publicação, não para uso clínico. Não serve para alterar o código (veja electronic-patient-record-maintainer-skill).

**NÃO É PARA USO CLÍNICO.** O repositório é uma estrutura inicial anterior à publicação (marco M0). Nunca introduza dados reais de utentes e nunca o descreva como certificado, conforme ou validado clinicamente. O que existe hoje está em `spec/14-implementation-status.md` (gerado por `scripts/generate-status.sh`); o caminho até à produção está em `governance/production-readiness.md`. Se esta competência e um documento discordarem, vale o documento.

## O que é

Um processo clínico eletrónico cujo registo é **só de acrescento** (não há caminho para apagar dados clínicos; `audit_events` é protegida por acionadores da base de dados), em que cada leitura e cada escrita é **auditada** (encadeamento por hash), e cujo emparelhamento da identidade do utente é **explicável**: diz porque é que dois registos parecem a mesma pessoa e recusa em vez de adivinhar.
Cinco projetos vivem num só repositório:

| Diretório | O que é |
|---|---|
| `electronic-patient-record-service-with-rust/` | API REST (e FHIR) com Axum e `axa` sobre o PostgreSQL 19 |
| `electronic-patient-record-matcher-with-rust/` | biblioteca Rust pura; o tipo de identidade `Patient` e o motor de emparelhamento |
| `electronic-patient-record-ui-with-svelte/` | interface clínica SvelteKit 3 / Svelte 5 com um proxy da interface (backend-for-frontend) |
| `electronic-patient-record-mobile-app-with-swift/`, `...-with-kotlin/` | estruturas iniciais de iOS e Android sobre o Lily Design System |

## Executar

É preciso Podman com Compose (não Docker), ou Rust 1.100.1 mais PostgreSQL 19; Node 26 e pnpm para a interface.

```sh
# API with its database and cache. Login is ON: the API refuses to start without the keys that verify tokens.
POSTGRES_PASSWORD=change-me EPR_PASETO_KEYS_URL=https://auth.example.com/.well-known/paseto-keys \
  podman compose up -d --build --wait
curl -fsS http://127.0.0.1:1241/_health/live      # use 127.0.0.1: localhost may resolve to ::1 and reach another project

# UI is the compose profile `ui` (http://localhost:3000), or from source against a running API:
cd electronic-patient-record-ui-with-svelte && pnpm install && pnpm dev

# Try the matcher alone: compare two patient JSON files and read the explanation
cd electronic-patient-record-matcher-with-rust && cargo run -- a.json b.json
```

- Um Keycloak de desenvolvimento, mais Postgres e Redis autónomos no Podman: `operations/keycloak/README.md`, `scripts/podman-postgres.sh`, `scripts/podman-redis.sh`, `scripts/keycloak-dev-token.sh`.
- As definições usam o prefixo `EPR_` (`EPR_PASETO_KEYS_URL`, `EPR_KEYCLOAK_URL`, `EPR_REDIS_URL`, ...); o `AGENTS.md` do serviço e o `compose.yaml` listam-nas. `electronic-patient-record check` valida as definições do `axa` sem base de dados.
- O início de sessão é obrigatório; só pode estar desligado em `development`, `test` e `container-dev`. A produção com o início de sessão desligado é recusada.
- A imagem da API compila dois crates FHIR e precisa de uma máquina virtual do Podman com cerca de 16 GB ou mais, ou o `rustc` é terminado.

## Utilizar a API

- A API não tem versão em `/api`; escolhe-se a versão com o cabeçalho de pedido `Accepts-version`. Não existe `/api/v1`.
- Envie `Authorization: Bearer <token>`: um token `v4.` é um token PASETO, qualquer outro vai para o Keycloak. O que quem chama pode fazer vem apenas do atributo `role` do token.
- Cada rota tem uma linha no `TABLE` de `src/routes.rs` do serviço. Uma rota que não esteja nele responde `403` a todos. As rotas estão descritas em `spec/09-api-surface.md`; o serviço em execução serve o OpenAPI.
- `POST /api/patients/compare` explica um emparelhamento de utentes; os utentes são criados, lidos, atualizados e pesquisados como versões só de acrescento; o consentimento pode ocultar a identidade de um utente a funções nomeadas.
- Os mapeamentos para `Patient` do FHIR R4, ADT do HL7 v2 e a verificação de identificador do SNOMED são código de biblioteca em `src/interop`, ainda sem ponto de acesso.

## O que o produto faz, por isso não "corrija"

- **Evidência em falta é `null` com um motivo, nunca zero**, e um campo em falta bloqueia uma ligação automática de utentes; nunca conta como concordância.
- **Nada é apagado.** Uma correção é uma nova versão ("registado por engano", com um motivo).
- **As recusas do emparelhador são deliberadas.** Um emparelhamento incerto é um conselho com motivos, não uma ligação.
- As traduções (por exemplo, para galês) são automáticas até um falante as rever (`governance/translation-review.md`).

## Quando não funciona

- Não arranca: faltam as chaves dos tokens ou o endereço das chaves, ou o início de sessão está desligado em produção. O erro indica a definição.
- `401` com `keycloak: ... InvalidSignature`: muitas vezes o relógio da máquina virtual do Podman está desfasado e os tokens já nascem expirados. Compare `date -u +%s` com `podman exec <container> date -u +%s`; reponha com `podman machine ssh "sudo date -u -s @$(date -u +%s)"`.
- `403` numa rota que parece nova: não tem linha na tabela de rotas, ou a função não tem a permissão.
- Porta 5432, 6379 ou 4173 ocupada: substitua com `TEST_DB_PORT`, `TEST_REDIS_PORT`, `PW_PORT` (veja o `AGENTS.md` da raiz).
- Sondas de saúde: `/_health/live`.

## Onde estão os documentos

`README.md`, `spec/index.md` (a especificação), `docs/index.md` (pilares de qualidade: segurança do utente, privacidade, segurança informática, auditabilidade, interoperabilidade), `operations/`, `governance/`, `plan.md` (pesquisa e decisões), `tasks.md` (trabalho pendente), `CHANGELOG.md` (cada entrada diz o que não foi verificado), `llms.txt` (todos os documentos listados). Para alterar o repositório, utilize `electronic-patient-record-maintainer-skill`.

## Outras línguas

Esta competência também está escrita em mais 20 línguas, em `locales/<locale>.md` junto a este ficheiro: `ar-001 bn-001 cy-001 da-001 de-001 es-001 fr-001 hi-001 id-001 it-001 ja-001 ko-001 nl-001 pt-001 pt-pt ru-001 sv-001 sw-001 ur-001 vi-001 zh-001 zh-tw`.
Uma localização regional lê o ficheiro `-001` da sua língua (`es-mx` lê `es-001`), exceto `pt-pt` e `zh-tw`, que têm o seu próprio. Se a pessoa lhe escrever numa delas, leia também esse ficheiro. As traduções são **automáticas e não foram revistas** por um falante; este texto em inglês vale onde houver diferença. Os comandos, os caminhos, os nomes das definições e o código ficam em inglês em todas as línguas.
