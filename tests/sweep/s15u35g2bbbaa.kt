// An extension reference that fits the expected function type (its return is the expected Int): accepted,
// bound and unbound, and still runs.
fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int = finish(step(step(start)))

fun String.weight(): Int = length * 3

fun String.tag(extra: Int): Int = length + extra

fun main() {
    println(twice("q", { it + it }, String::weight))
    println(twice("abc", { it + "x" }, String::weight))
    val f: (String) -> Int = String::weight
    println(f("hello"))
    val h: () -> Int = "bound"::weight
    println(h())
    println(twice("ab", { it + it }, String::length))
}
