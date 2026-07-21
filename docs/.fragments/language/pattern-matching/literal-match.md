```tyrus
const day: string = "Monday";

match (day) {
    ("Saturday" | "Sunday") => {
        console.log("Weekend");
    }
    ("Monday" | "Tuesday" | "Wednesday" | "Thursday" | "Friday") => {
        console.log("Weekday");
    }
    _ => {
        console.log("Invalid day");
    }
}
// "Weekday"
```
