var TyrusExamples = (function () {
    var examples = [
        {
            name: 'Hello World',
            code: 'function main(): void {\n    print("Hello, Tyrus!");\n}'
        },
        {
            name: 'Fibonacci',
            code: 'function fibonacci(n: i32): i32 {\n    if n <= 1 { return n; }\n    return fibonacci(n - 1) + fibonacci(n - 2);\n}\n\nfunction main(): void {\n    print(fibonacci(10));\n}'
        },
        {
            name: 'Match with Option',
            code: 'function main(): void {\n    let x = Some(42);\n    match x {\n        Some(v) => print("Value: {}", v),\n        None => print("No value")\n    }\n}'
        },
        {
            name: 'Loops',
            code: 'function main(): void {\n    for i in 0..5 {\n        print("Iteration: {}", i);\n    }\n\n    let mut count = 0;\n    while count < 3 {\n        print("Count: {}", count);\n        count++;\n    }\n}'
        },
        {
            name: 'Const and Immutability',
            code: 'const MAX_SIZE: i32 = 100;\n\nfunction main(): void {\n    let x = 42;\n    print("x = {}", x);\n\n    const y = 100;\n    print("y = {}", y);\n    print("MAX_SIZE = {}", MAX_SIZE);\n}'
        },
        {
            name: 'Enums',
            code: 'import { OsPlatform } from "tyrus:os";\n\nfunction main(): void {\n    let platform = OsPlatform.Linux;\n    match platform {\n        OsPlatform.Linux => print("Running on Linux"),\n        OsPlatform.MacOS => print("Running on macOS"),\n        OsPlatform.Windows => print("Running on Windows"),\n        _ => print("Unknown platform")\n    }\n}'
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
