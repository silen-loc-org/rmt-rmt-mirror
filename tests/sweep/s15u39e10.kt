// A vararg of a value class over a String (boxed per element) and a member call on one (no unbox of the String).
@JvmInline
value class Sku(val code: String) {
    fun prefix(): String = code.substringBefore('-')
}

@JvmInline
value class Qty(val units: Int)

fun main() {
    val xs = listOf(Sku("AB-1"), Sku("CD-2"))
    println(xs)
    println(xs.lastOrNull())
    println(listOf(Sku("Q-5")).single())
    println(Sku("Q-5").prefix())
    println(Sku("Q-5").prefix().repeat(2))
    val qs = listOf(Qty(1), Qty(2), Qty(3))
    println(qs)
    println(qs.size)
}
