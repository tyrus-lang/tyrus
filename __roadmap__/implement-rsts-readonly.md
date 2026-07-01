# Implementação de `readonly` na rsts

## Visão geral

O `readonly` na rsts deve oferecer imutabilidade segura e previsível, mantendo uma sintaxe familiar para quem vem do TypeScript, mas com garantias mais fortes por causa do compilador nativo, ownership e borrow checker.

A ideia é permitir dois níveis:

1. `readonly` em propriedade de interface.
2. `readonly` aplicado ao tipo inteiro, com imutabilidade profunda.

---

## Objetivos

- Permitir propriedades individuais imutáveis em interfaces.
- Permitir `readonly Type` como imutabilidade profunda.
- Impedir mutação de campos internos, arrays e objetos aninhados.
- Integrar com ownership e borrowing.
- Integrar com type checker, LSP e diagnósticos.
- Manter sintaxe próxima do TypeScript.
- Evitar uma nova keyword como `immutable`.
- Usar `readonly`, que já é familiar para devs TypeScript.

---

## Sintaxe básica

### Propriedade readonly

```rsts
interface User {
    readonly id: i64;
    name: string;
}
```

Regra:

```text
Somente a propriedade `id` não pode ser alterada depois da criação.
```

Exemplo:

```rsts
const user: User = {
    id: 1,
    name: "Ada"
};

user.id = 2;       // erro
user.name = "Ana"; // permitido se `user` for mutável
```

---

### Tipo readonly profundo

```rsts
const user: readonly User = getUser();
```

Regra:

```text
Tudo dentro de `user` é profundamente readonly.
```

Exemplo:

```rsts
user.name = "Ana";          // erro
user.profile.city = "Rio";  // erro
user.tags.push("admin");    // erro
```

---

## Diferença entre `const` e `readonly`

### `const`

```rsts
const user: User = getUser();
```

`const` significa:

```text
a variável `user` não pode ser reatribuída
```

Mas não necessariamente impede mutação interna:

```rsts
user.name = "Ana"; // pode ser permitido, dependendo do tipo e ownership
```

---

### `readonly`

```rsts
const user: readonly User = getUser();
```

`readonly` significa:

```text
o valor e todos os dados alcançáveis por ele não podem ser modificados
```

---

## Exemplos

### Exemplo 1 — propriedade individual readonly

```rsts
interface Product {
    readonly id: i64;
    name: string;
    price: f64;
}

let product: Product = {
    id: 1,
    name: "Mouse",
    price: 99.9
};

product.name = "Mouse Gamer"; // ok
product.price = 129.9;        // ok
product.id = 2;               // erro
```

Diagnóstico:

```text
error[readonly-property-assignment]: cannot assign to readonly property `id`
```

---

### Exemplo 2 — objeto profundamente readonly

```rsts
interface Address {
    city: string;
    state: string;
}

interface User {
    id: i64;
    name: string;
    address: Address;
}

const user: readonly User = getUser();

user.name = "Grace";           // erro
user.address.city = "São Paulo"; // erro
```

Diagnóstico:

```text
error[readonly-assignment]: cannot mutate value of type `readonly User`
```

---

### Exemplo 3 — arrays readonly

```rsts
const names: readonly string[] = ["Ada", "Grace"];

names[0] = "Linus";     // erro
names.push("Dennis");   // erro
names.includes("Ada");  // ok
```

Regra:

```text
Métodos que leem são permitidos.
Métodos que modificam são proibidos.
```

Métodos permitidos em `readonly T[]`:

```text
includes
indexOf
lastIndexOf
slice
concat
join
map
filter
reduce
find
some
every
forEach
toReversed
toSorted
```

Métodos proibidos em `readonly T[]`:

```text
push
pop
shift
unshift
reverse
sort
splice
fill
copyWithin
```

Observação: métodos como `toReversed` e `toSorted` são permitidos porque retornam novo array.

---

### Exemplo 4 — readonly em parâmetro

```rsts
function printUser(user: readonly User): void {
    console.log(user.name);
    user.name = "Ana"; // erro
}
```

Benefício:

```text
A função declara que não modifica o usuário.
```

Isso ajuda o chamador e o compilador.

---

### Exemplo 5 — interação com borrowing

```rsts
function readUser(user: &User): void {
    console.log(user.name);
}
```

Uma referência imutável `&User` já impede mutação via aquela referência.

Mas:

```rsts
readonly User
```

é mais forte, porque o próprio valor é profundamente imutável.

Regras recomendadas:

```text
&readonly User
→ referência imutável para valor profundamente readonly

&mut readonly User
→ proibido

&mut User
→ permitido apenas se o valor original não for readonly
```

---

## Regras semânticas

### 1. `readonly` em propriedade

```rsts
interface User {
    readonly id: i64;
}
```

Impede:

```rsts
user.id = 2;
```

Mas não torna o objeto inteiro readonly.

---

### 2. `readonly Type`

```rsts
readonly User
```

Aplica readonly profundo:

```text
User
Address
Array
Object literals
Campos aninhados
```

---

### 3. readonly é transitivo

```rsts
const user: readonly User = getUser();
```

Se `User` contém:

```rsts
profile: Profile;
```

então:

```text
profile também é readonly
```

---

### 4. readonly não altera layout de memória

`readonly` é uma propriedade semântica do type checker.

Por baixo dos panos:

```text
readonly User
User
```

podem ter o mesmo layout LLVM.

A diferença é nas operações permitidas.

---

### 5. readonly não é cast implicitamente para mutable

Permitido:

```rsts
const user: User = getUser();
const readonlyUser: readonly User = user;
```

Proibido:

```rsts
const readonlyUser: readonly User = getUser();
const mutableUser: User = readonlyUser; // erro
```

Diagnóstico:

```text
error[readonly-to-mutable]: cannot assign readonly value to mutable type
```

---

### 6. Escape de mutabilidade

Proibir que um valor readonly seja passado para função que exige mutabilidade:

```rsts
function updateUser(user: &mut User): void {
    user.name = "Ana";
}

const user: readonly User = getUser();

updateUser(&mut user); // erro
```

---

## Type checker

O type checker deve carregar a informação de readonly em cada tipo.

Estrutura conceitual:

```ts
type Type = {
    kind: TypeKind;
    readonly: boolean;
    deepReadonly: boolean;
};
```

Ou:

```ts
type Type =
    | PrimitiveType
    | InterfaceType
    | ArrayType
    | ReadonlyType;
```

Modelo recomendado:

```ts
type ReadonlyType = {
    kind: "ReadonlyType";
    inner: Type;
    deep: true;
};
```

---

## Verificações do checker

### Atribuição em propriedade readonly

```rsts
user.id = 2;
```

Se `id` é propriedade readonly:

```text
erro
```

---

### Atribuição dentro de `readonly Type`

```rsts
user.name = "Ana";
```

Se `user` tem tipo `readonly User`:

```text
erro
```

---

### Chamada de método mutável

```rsts
names.push("Ada");
```

Se `names` é `readonly string[]`:

```text
erro
```

---

### Passagem para parâmetro mutável

```rsts
update(&mut user);
```

Se `user` é readonly:

```text
erro
```

---

### Retorno mutable a partir de readonly

```rsts
function getProfile(user: readonly User): Profile {
    return user.profile; // deve retornar readonly Profile ou erro
}
```

Regra recomendada:

```text
Acessar campo de readonly User preserva readonly.
```

Então:

```rsts
const profile = user.profile;
```

tipo:

```text
readonly Profile
```

---

## Interação com interfaces

### Interface com readonly parcial

```rsts
interface User {
    readonly id: i64;
    name: string;
}
```

Permite:

```rsts
let user: User = getUser();

user.name = "Ana"; // ok
user.id = 2;       // erro
```

---

### Interface usada como readonly profunda

```rsts
const user: readonly User = getUser();
```

Agora:

```rsts
user.name = "Ana"; // erro
user.id = 2;       // erro
```

Mesmo que `name` não seja readonly na interface.

---

## Interação com object literals

```rsts
const user: readonly User = {
    id: 1,
    name: "Ada",
    address: {
        city: "Rio"
    }
};
```

O object literal é criado normalmente, mas depois de atribuído ao tipo `readonly User`, todas as mutações são proibidas.

---

## Interação com `as const`

Se a rsts implementar `as const`, ele pode gerar tipo profundamente readonly:

```rsts
const config = {
    port: 3000,
    mode: "dev"
} as const;
```

Tipo inferido:

```text
readonly {
    readonly port: 3000;
    readonly mode: "dev";
}
```

Isso combina com o modelo do TypeScript, mas com enforcement real no compilador.

---

## Interação com Validator Decorations

Validators não são mutabilidade.

Exemplo:

```rsts
interface UserInput {
    @email()
    readonly email: string;
}
```

Aqui:

```text
@email valida formato
readonly impede alteração posterior
```

Os dois recursos são complementares.

---

## Interação com SQL tipado

Com SQL tipado:

```rsts
const user: readonly UserSummary = sql`
    SELECT *
    FROM users
`;
```

O decoder gera o objeto e ele já nasce como profundamente readonly.

Útil para:

```text
DTOs
respostas HTTP
dados de cache
queries de leitura
```

---

## Interação com HTTP

Handlers podem retornar valores readonly:

```rsts
router.get("/users/:id", (): readonly UserSummary => {
    return getUserSummary();
});
```

Benefício:

```text
O handler não pode alterar acidentalmente o objeto antes de responder.
```

---

## Interação com cache

```rsts
const cachedUsers: readonly UserSummary[] = cache.get("users");
```

Impede mutação acidental do cache compartilhado:

```rsts
cachedUsers.push(user); // erro
cachedUsers[0].name = "Ana"; // erro
```

---

## Codegen LLVM

`readonly` geralmente não precisa alterar o layout LLVM.

Ele atua principalmente em:

```text
type checker
borrow checker
diagnostics
LSP
otimizações
```

O compilador pode usar readonly para otimizar:

- evitar cópias defensivas;
- permitir compartilhamento seguro;
- marcar memória como somente leitura quando possível;
- melhorar alias analysis.

Mas a primeira implementação pode ser somente semântica.

---

## Diagnósticos

### Atribuição em propriedade readonly

```text
error[readonly-property-assignment]: cannot assign to readonly property `id`
  --> src/user.rsts:10:6
   |
10 | user.id = 2;
   |      ^^
   |
note: property `id` is declared readonly here
```

---

### Mutação de valor readonly

```text
error[readonly-assignment]: cannot mutate readonly value
  --> src/user.rsts:12:1
   |
12 | user.name = "Ana";
   | ^^^^^^^^^
   |
note: `user` has type `readonly User`
```

---

### Método mutável em readonly array

```text
error[readonly-method-call]: method `push` cannot be called on readonly array
  --> src/main.rsts:5:7
   |
5 | names.push("Ada");
   |       ^^^^
```

---

### Passagem para função mutável

```text
error[readonly-borrow-mut]: cannot mutably borrow readonly value
```

---

## LSP

O Language Server deve oferecer:

- hover mostrando `readonly`;
- diagnóstico em tempo real;
- autocomplete que oculta métodos mutáveis em `readonly T[]`;
- quick fix para adicionar `readonly`;
- quick fix para remover mutação inválida;
- signature help preservando `readonly` em parâmetros.

Exemplo de hover:

```text
user: readonly User

This value is deeply readonly.
Nested properties cannot be mutated.
```

---

## Formatter

O `rsts fmt` deve preservar:

```rsts
const user: readonly User = getUser();
```

E formatar propriedades:

```rsts
interface User {
    readonly id: i64;
    name: string;
}
```

---

## Linter

Regras possíveis para `rsts-lint`:

```json
{
  "prefer-readonly-parameter": "info",
  "prefer-readonly-array": "info",
  "no-unnecessary-mutability": "warn"
}
```

### `prefer-readonly-parameter`

Sugere `readonly` em parâmetros que não são modificados:

```rsts
function printUser(user: User): void {
    console.log(user.name);
}
```

Sugestão:

```rsts
function printUser(user: readonly User): void {
    console.log(user.name);
}
```

---

## Roadmap de implementação

### Fase 1 — Parser

- Adicionar suporte a `readonly` antes de propriedades de interface.
- Adicionar suporte a `readonly` em posição de tipo.
- Garantir spans corretos.

Exemplos:

```rsts
readonly id: i64;
const user: readonly User = getUser();
const names: readonly string[] = [];
```

---

### Fase 2 — AST

Adicionar flags ou nós específicos:

```ts
type InterfaceProperty = {
    name: string;
    type: TypeNode;
    readonly: boolean;
};

type ReadonlyTypeNode = {
    kind: "ReadonlyType";
    inner: TypeNode;
};
```

---

### Fase 3 — Resolver

- Resolver `readonly User` como tipo especial.
- Garantir que `readonly` não seja usado como identificador comum.
- Associar readonly a propriedades e tipos.

---

### Fase 4 — Type checker

- Proibir atribuição em propriedade readonly.
- Proibir mutação profunda de `readonly Type`.
- Propagar readonly em acesso a propriedades.
- Proibir chamada de métodos mutáveis em arrays readonly.
- Proibir passagem para `&mut`.
- Proibir cast implícito de readonly para mutable.

---

### Fase 5 — Borrow checker

- Integrar readonly com empréstimos.
- Permitir `&readonly T`.
- Proibir `&mut readonly T`.
- Garantir que readonly não escape para mutável.

---

### Fase 6 — Arrays

- Separar métodos mutáveis e não mutáveis.
- Gerar diagnósticos para métodos mutáveis.
- Preservar readonly em elementos.

Exemplo:

```rsts
const users: readonly User[] = getUsers();
const user = users[0];
```

Tipo de `user`:

```text
readonly User
```

---

### Fase 7 — LSP

- Hover.
- Completion.
- Diagnostics.
- Quick fixes.
- Signature help.

---

### Fase 8 — Linter

- `prefer-readonly-parameter`.
- `prefer-readonly-array`.
- `no-unnecessary-mutability`.

---

### Fase 9 — Otimizações

- Usar readonly para alias analysis.
- Marcar constantes globais como read-only quando possível.
- Evitar cópias defensivas.

---

## Testes positivos

### Propriedade readonly

```rsts
interface User {
    readonly id: i64;
    name: string;
}

let user: User = {
    id: 1,
    name: "Ada"
};

user.name = "Ana";
```

---

### Tipo readonly profundo

```rsts
interface User {
    name: string;
}

const user: readonly User = {
    name: "Ada"
};

console.log(user.name);
```

---

### Array readonly com método de leitura

```rsts
const names: readonly string[] = ["Ada"];

console.log(names.includes("Ada"));
```

---

### Parâmetro readonly

```rsts
function printUser(user: readonly User): void {
    console.log(user.name);
}
```

---

## Testes negativos

### Mutação de propriedade readonly

```rsts
interface User {
    readonly id: i64;
}

let user: User = {
    id: 1
};

user.id = 2;
```

---

### Mutação profunda

```rsts
interface Address {
    city: string;
}

interface User {
    address: Address;
}

const user: readonly User = getUser();

user.address.city = "SP";
```

---

### Método mutável em array readonly

```rsts
const names: readonly string[] = ["Ada"];

names.push("Grace");
```

---

### Borrow mutável de readonly

```rsts
const user: readonly User = getUser();

updateUser(&mut user);
```

---

### Assign readonly para mutable

```rsts
const readonlyUser: readonly User = getUser();

const user: User = readonlyUser;
```

---

## Decisões finais

- Usar `readonly`, não `immutable`.
- `readonly` em propriedade afeta apenas aquela propriedade.
- `readonly Type` significa deep readonly.
- `const` impede reatribuição da variável.
- `readonly` impede mutação do valor.
- `readonly` deve ser transitivo.
- Arrays readonly não permitem métodos mutáveis.
- `readonly` deve integrar com borrow checker.
- `readonly` não precisa mudar layout LLVM inicialmente.
- O LSP deve entender e mostrar readonly.
- O linter pode sugerir readonly em casos seguros.
