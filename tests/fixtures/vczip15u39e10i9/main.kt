@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val units: Int)

fun pairs(skus: List<Sku>, qtys: List<Qty>): List<Pair<Sku, Qty>> = skus.zip(qtys)

fun main() {
    val skus = listOf(Sku("a"), Sku("b"), Sku("c"))
    val qtys = listOf(Qty(1), Qty(2))
    println(skus.zip(qtys))
    println(pairs(skus, qtys))
    println(skus.zip(qtys) { s, q -> "${s.code}:${q.units}" })
    println(qtys.zip(skus) { q, s -> s to q.units })
    val first = skus.zip(listOf(3, 4))
    println(first.map { it.first.code })
}
