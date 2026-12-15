// A property reference that fits the expected function type (its return type is a subtype of the expected
// return type, or the expected return is a type variable): these are accepted and still run.
fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int = finish(step(step(start)))

fun <T, R> pipeline(start: T, step: (T) -> T, finish: (T) -> R): R = finish(step(start))

fun main() {
    println(twice("q", { it + it }, String::length))
    println(pipeline("abc", { it + it }, finish = String::length))
    println(pipeline("abc", { it.uppercase() }, finish = String::length))
    val any: (String) -> Any = String::length
    println(any("hello"))
}
