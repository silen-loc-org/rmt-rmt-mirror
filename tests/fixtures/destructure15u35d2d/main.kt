data class Tx(val id: Int, val kind: String, val cents: Long)

class Ledger(private val log: List<Tx>) {
    fun summary(): Map<String, Long> = log.groupBy { it.kind }.mapValues { (_, txs) -> txs.sumOf { it.cents } }

    fun both(): Map<String, Int> = log.groupBy { it.kind }.mapValues { (k, txs) -> k.length + txs.size }

    fun underscore(): Map<String, Int> = log.groupBy { it.kind }.mapValues { (_, txs) ->
        txs.size
    }

    fun nonInline(): List<Long> {
        val f: (Pair<String, Long>) -> Long = { (_, cents) -> cents * 2 }
        return listOf(Pair("a", 1L)).map(f)
    }
}

fun main() {
    val l = Ledger(listOf(Tx(1, "a", 5), Tx(2, "b", 7), Tx(3, "a", 9)))
    println(l.summary())
    println(l.both())
    println(l.underscore())
    println(l.nonInline())
}
