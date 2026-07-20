```tyrus
const day: string = "Monday";

match (day) {
    when ("Saturday" | "Sunday") => {
        console.log("Weekend");
    }
    when ("Monday" | "Tuesday" | "Wednesday" | "Thursday" | "Friday") => {
        console.log("Weekday");
    }
    _ => {
        console.log("Invalid day");
    }
}
// "Weekday"
```
