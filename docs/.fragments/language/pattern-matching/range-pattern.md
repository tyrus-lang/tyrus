```tyrus
const getLetterGrade = (score: u8): string => {
    match (score) {
        90..=100 => {
            return "A";
        }
        80..=89 => {
            return "B";
        }
        70..=79 => {
            return "C";
        }
        60..=69 => {
            return "D";
        }
        0..=59 => {
            return "F";
        }
        _ => {
            return "Invalid Score";
        }
    }
};

print(getLetterGrade(95)); // A
print(getLetterGrade(80)); // B
print(getLetterGrade(79)); // C
print(getLetterGrade(61)); // D
print(getLetterGrade(59)); // F
print(getLetterGrade(150)); // Invalid Score
```
