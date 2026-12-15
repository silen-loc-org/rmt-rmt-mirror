@JvmInline
value class Qty(val units: Int)

fun main() {
    val a: (Qty) -> String = { "v=$it" }
    println(a(Qty(1)))
    val c: (Qty) -> Boolean = { it == Qty(3) }
    println(c(Qty(3)))
}
