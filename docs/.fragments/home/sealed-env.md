```json
{
  "security": {
    "envFile": ".env",
    "envSealed": true
  }
}
```

```text
# .env (local secrets)         # .env.example (mirrored & committed)
PORT=8080                      PORT=
DATABASE_URL=postgres://...    DATABASE_URL=
API_SECRET=super_secret        API_SECRET=
```

