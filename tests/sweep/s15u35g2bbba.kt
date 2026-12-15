// A function reference that fits the expected function type (its return type is a subtype of the expected
// return type, or the expected return is a type variable): these are accepted and still run.
fun <T> twice(start: T, step: (T) -> T, finish: (T) -> Int): Int = finish(step(step(start)))

fun <T, R> pipeline(start: T, step: (T) -> T, finish: (T) -> R): R = finish(step(start))

fun len(s: String): Int = s.length

fun shout(s: String): Any = s.uppercase()

fun main() {
    println(twice("q", { it + it }, ::len))
    println(pipeline("abc", { it + it }, finish = ::len))
    println(pipeline("abc", { it.uppercase() }, finish = ::len))
    val any: (String) -> Any = ::len
    println(any("hello"))
    val shouting: (String) -> Any = ::shout
    println(shouting("hi"))
}
