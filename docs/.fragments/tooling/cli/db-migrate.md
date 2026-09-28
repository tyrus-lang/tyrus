```sh
tyrus db migrate create add_users
# Edit db/migrations/0001_add_users.sql before applying it.
tyrus db migrate status
tyrus db migrate apply
tyrus db introspect
tyrus db seed create default_roles
tyrus db seed status
tyrus db seed apply
```
