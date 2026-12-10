// A value class of the module given to a type parameter of a user inline function (`twice`, `show`): kept as its
// underlying String in the body, as kotlinc does (row 15u39e10). `println` of the call boxes it.
@JvmInline
value class Sku(val code: String) {
    operator fun plus(o: Sku) = Sku(code + o.code)
}

inline fun <T> twice(t: T, f: (T) -> T): T = f(f(t))

inline fun <T> show(t: T, f: (T) -> String): String = f(t)

fun main() {
    println(twice(Sku("a")) { Sku(it.code + "b") })
    println(twice(Sku("x")) { it })
    println(twice(Sku("y")) { it + Sku("!") })
    println(show(Sku("s")) { it.code + "?" })
    val s = twice(Sku("q")) { Sku(it.code + "-") }
    println(s.code)
    println(twice(Sku("n")) { it }.code.length)
}
