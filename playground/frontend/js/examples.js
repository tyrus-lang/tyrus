var TyrusExamples = (function () {
    var examples = [
        {
            name: 'Hello World',
            code: `const main = (): void => {
    print("Hello, World!");
};
`,
        },
        {
            name: 'Fibonacci',
            code: `function fibonacci(n: i32): i32 {
    if (n <= 1) {
        return n; 
    }

    return fibonacci(n - 1) + fibonacci(n - 2);
}

const main = (): void => {
    print(\`fibonacci(10) = \${fibonacci(10)}\`);
};
`,
        },
        {
            name: 'Match with Option',
            code: `// tyrus has no \`null\`. Absence of a \`T?\` is produced explicitly by a bare
// \`return;\`, and read back with \`match\` against \`None\` / a binding arm.
const findUser = (id: i32): string? => {
    if (id === 1) {
        return "Ada";
    }

    return; // absence
};

const describe = (id: i32): void => {
    const found = findUser(id);

    match (found) {
        None => { print(\`user \${id}: not found\`); }
        value => { print(\`user \${id}: \${value}\`); }
    }
};

const main = (): void => {
    describe(1);
    describe(2);
};
`
        },
        {
            name: 'Loops',
            code: 'const main = (): void => {\n    for (const i of 0..5) {\n        print(`Iteration ${i}`);\n    }\n\n    let count = 0;\n    while (count < 3) {\n        print(`Count ${count}`);\n        count++;\n    }\n}\n'
        },
        {
            name: 'const and Immutability',
            code: `const main = (): void => {
    const name = "Tyrus";
    const numbers: i32[] = [1, 2, 3];

    print(\`name = \${name}\`);
    print("numbers =", numbers);
    print(\`sum = \${numbers[0] + numbers[1] + numbers[2]}\`);

    // Unlike \`let\`, a \`const\` array is deeply immutable: the compiler
    // rejects mutation through the binding, not just reassignment of it.
    // Both of the lines below fail to compile if uncommented:
    // numbers[0] = 9;
    // numbers.push(4);
};
`
        },
        {
            name: 'Enums',
            code: `enum Status {
    Success,
    Error,
    Pending,
}

const describeStatus = (status: Status): void => {
    if (status === Status.Success) {
        print("status: success");
    } else if (status === Status.Error) {
        print("status: error");
    } else {
        print("status: pending");
    }
};

const main = (): void => {
    describeStatus(Status.Success);
    describeStatus(Status.Error);
    describeStatus(Status.Pending);
};
`
        },
        {
            name: 'Pipe Operator',
            code: 'const double = (n: i32): i32 => n * 2;\nconst increment = (n: i32): i32 => n + 1;\nconst square = (n: i32): i32 => n * n;\n\nconst divide = (a: f64, b: f64): f64 => a / b;\n\nconst main = (): void => {\n    // Pipe chains read top-to-bottom\n    const result = 5 |> double |> increment |> square;\n    print(`result = ${result}`);  // 121\n\n    // Without %, pipe injects as first argument\n    const a = 100.0 |> divide(%, 4.0);  // divide(100, 4)\n    print(`100 / 4 = ${a}`);  // 25\n\n    // With %, you control the position\n    const b = 100.0 |> divide(4.0, %);  // divide(4, 100)\n    print(`4 / 100 = ${b}`);  // 0.04\n};\n'
        },
        {
            name: 'Arrays',
            code: 'const main = (): void => {\n    let numbers: i32[] = [10, 20, 30];\n    for (const n of numbers) {\n        print(n);\n    }\n    print("Length:", numbers.length);\n}\n'
        }
    ];

    function load(selectId) {
        var select = document.getElementById(selectId);

        examples.forEach(function (example, index) {
            var option = document.createElement('option');
            option.value = index;
            option.textContent = example.name;
            select.appendChild(option);
        });

        select.addEventListener('change', function (e) {
            var index = parseInt(e.target.value);
            var editor = TyrusEditor.getEditor();
            if (editor) {
                editor.setValue(examples[index].code);
            }
        });

        if (examples.length > 0) {
            var editor = TyrusEditor.getEditor();
            if (editor) {
                editor.setValue(examples[0].code);
            }
        }
    }

    function getAll() {
        return examples;
    }

    return { load: load, getAll: getAll };
})();
