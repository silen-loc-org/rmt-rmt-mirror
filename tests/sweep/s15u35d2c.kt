class LE(msg: String) : RuntimeException(msg)

class L {
    var n = 0L
    fun strict(t: Int): Long = if (t > 0) t.toLong() + n else throw LE("neg $t")
    fun ratio(t: Int): Double = if (t > 0) t / 2.0 else throw LE("ratio $t")
}

fun main() {
    val l = L()
    val txs = listOf(1, 2, -3)
    for (tx in txs) {
        println("tx $tx")
    }
    try {
        l.strict(6)
    } catch (e: LE) {
        println("caught ${e.message}")
    }
    println(l.strict(7))
    for (tx in txs) {
        try {
            l.ratio(tx)
        } catch (e: LE) {
            println("ratio ${e.message}")
        }
        println(tx)
    }
    println(l.ratio(3))
}
