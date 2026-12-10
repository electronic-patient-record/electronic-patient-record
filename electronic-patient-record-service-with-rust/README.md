# electronic-patient-record (service)

REST service on Axum and `axa`. Scaffold; **not for clinical use**.

```sh
TEST_DB_PORT=5543 TEST_REDIS_PORT=6390 podman compose -f compose.test.yaml up -d --wait
DB_URL=postgres://loco:loco@localhost:5543/electronic_patient_record_test cargo run -- start
curl -s 127.0.0.1:1241/_health/live
cargo test --lib
```

Development config has login off; any other environment has it on and needs `EPR_PASETO_KEYS` or
`EPR_PASETO_KEYS_URL`. See [`spec/index.md`](https://github.com/electronic-patient-record/electronic-patient-record/blob/main/electronic-patient-record-service-with-rust/spec/index.md).
