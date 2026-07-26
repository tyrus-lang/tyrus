```tyrus
const letterGrade = (score: i32): string => {
    match (score) {
        90..=100 => { return "A"; }
        80..89   => { return "B"; }
        ..60     => { return "F"; }
        100..    => { return "F"; }
    }
    return "?";
};

console.log(letterGrade(95));
// "A"
console.log(letterGrade(150));
// "F"
```
