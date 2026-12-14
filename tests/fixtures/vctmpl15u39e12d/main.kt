@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val n: Int)

fun main() {
    val a = Sku("apple")
    val stock = linkedMapOf(a to Qty(4))
    println("qty=${stock[a]}")
    val q: Qty? = stock[a]
    println("q=$q")
}
