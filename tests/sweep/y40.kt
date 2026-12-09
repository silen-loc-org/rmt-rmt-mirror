// A small bank ledger: custom exceptions, sealed results, an enum of transaction kinds, and a summary.
enum class Kind(val sign: Int) { DEPOSIT(1), WITHDRAW(-1), FEE(-1) { override fun label() = "fee!" };
    open fun label(): String = name.lowercase()
}

data class Tx(val id: Int, val kind: Kind, val cents: Long)

sealed interface Outcome {
    data class Applied(val balance: Long) : Outcome
    data class Rejected(val reason: String) : Outcome
}

class LedgerException(msg: String) : RuntimeException(msg)

class Ledger(private var balance: Long = 0L) {
    private val log = mutableListOf<Tx>()

    fun apply(tx: Tx): Outcome {
        val delta = tx.kind.sign * tx.cents
        if (balance + delta < 0) return Outcome.Rejected("tx ${tx.id} would overdraw by ${-(balance + delta)}")
        balance += delta
        log += tx
        return Outcome.Applied(balance)
    }

    fun strict(tx: Tx): Long = when (val o = apply(tx)) {
        is Outcome.Applied -> o.balance
        is Outcome.Rejected -> throw LedgerException(o.reason)
    }

    fun summary(): Map<Kind, Long> = log.groupBy { it.kind }.mapValues { (_, txs) -> txs.sumOf { it.cents } }
}

fun main() {
    val ledger = Ledger(1_000)
    val txs = listOf(
        Tx(1, Kind.DEPOSIT, 500),
        Tx(2, Kind.WITHDRAW, 1_200),
        Tx(3, Kind.WITHDRAW, 800),
        Tx(4, Kind.FEE, 50),
        Tx(5, Kind.DEPOSIT, 75),
    )
    for (tx in txs) {
        when (val r = ledger.apply(tx)) {
            is Outcome.Applied -> println("tx ${tx.id} ${tx.kind.label()} ok, balance ${r.balance}")
            is Outcome.Rejected -> println("tx ${tx.id} rejected: ${r.reason}")
        }
    }
    println(ledger.summary())
    try {
        ledger.strict(Tx(6, Kind.WITHDRAW, 99_999))
    } catch (e: LedgerException) {
        println("ledger: ${e.message}")
    } finally {
        println("audit done")
    }
    println(ledger.strict(Tx(7, Kind.DEPOSIT, 1)))
    println(Kind.entries.map { "${it.label()}:${it.sign}" })
}
