## Implement package manager

```json
{
  "name": "meu-app-backend",
  "version": "1.0.0",
  
  "security": {
    "libs": {
      "http-server": {
        "version": "1.4.0",
        "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "permissions": {
          "allow-net": false,
          "allow-env": false,
          "allow-read": false,
          "allow-write": false,
          "allow-run": false
        }
      },
      "utils-formatador": {
        "version": "1.0.0",
        "sha256": "9a32b0a71274351624732168532167fa890123719284351290312432174367ab",
        "permissions": {
          "allow-net": false,
          "allow-env": false,
          "allow-read": false,
          "allow-write": false,
          "allow-run": false
        }
      }
    }
  }
}
```
