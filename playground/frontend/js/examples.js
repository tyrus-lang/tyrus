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
            name: 'Match',
            code: `const main = (): void => {
    let status: i32 = 200;
    
    match (status) {
        (200) => { print("Status: OK") }
        (404) => { print("Status: Not Found") }
        _ => { print(\`Status: Other(\${ status })\`) }
    }
};
`
        },
        {
            name: 'Loops',
            code: 'const main = (): void => {\n    for (const i of 0..5) {\n        print(`Iteration ${i}`);\n    }\n\n    let count = 0;\n    while (count < 3) {\n        print(`Count ${count}`);\n        count++;\n    }\n}\n'
        },
        {
            name: 'Const and Immutability',
            code: 'const MAX_SIZE: i32 = 100;\n\nconst main = (): void => {\n    let x = 42;\n    print(`x = ${x}`);\n\n    const y = 100;\n    print(`y = ${y}`);\n    print(`MAX_SIZE = ${MAX_SIZE}`);\n}\n'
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
