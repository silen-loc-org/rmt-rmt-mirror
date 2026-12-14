// A SAM conversion of a generic `fun interface` over a value class, made in a public inline function's body: the
// lambda's class is byte-identical (row 15u40c5a), but the inlined `return` of the call is not stored in a local as
// kotlinc does (row 15u40c5a1).
fun interface Maker<T> {
    fun make(seed: Int): T
}

@JvmInline
value class Sku(val code: String)

inline fun build(s: Int): Sku {
    val m = Maker<Sku> { Sku("i" + it) }
    return m.make(s)
}

fun main() {
    println(build(3).code)
}
