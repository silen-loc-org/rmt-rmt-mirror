@JvmInline
value class Sku(val code: String)

inline fun <T> twice(t: T, f: (T) -> T): T = f(f(t))

inline fun <T> show(t: T, f: (T) -> String): String = f(t)

fun main() {
    val s = twice(Sku("a")) { Sku(it.code + "b") }
    println(s)
    println(s.code)
    val u = twice(Sku("x")) { it }
    println(u.code)
    println(show(Sku("s")) { it.code + "!" })
}
