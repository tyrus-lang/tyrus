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
@type(u16)                     @type(u16)
@port                          @port
PORT=8080                      PORT=

@type(string)                  @type(string)
@notEmpty                      @notEmpty
DATABASE_URL=postgres://...    DATABASE_URL=

@type(string)                  @type(string)
@notEmpty                      @notEmpty
API_SECRET=super_secret        API_SECRET=
```

