class LE(msg: String) : RuntimeException(msg)

class L {
    fun strict(t: Int): Long = if (t > 0) t.toLong() else throw LE("neg")
}

fun main() {
    val l = L()
    val txs = listOf(1, 2)
    for (tx in txs) {
        println(tx)
    }
    try {
        l.strict(6)
    } catch (e: LE) {
        println("caught ${e.message}")
    }
    println(l.strict(7))
}
