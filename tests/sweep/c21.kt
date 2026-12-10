// Simple bank ledger over a sealed Result type: generic sealed class, extension functions on it, and a fold.
sealed class Outcome<out T> {
    data class Good<T>(val value: T) : Outcome<T>()
    data class Bad(val reason: String) : Outcome<Nothing>()
    object Pending : Outcome<Nothing>()
}

fun <T, R> Outcome<T>.map(f: (T) -> R): Outcome<R> = when (this) {
    is Outcome.Good -> Outcome.Good(f(value))
    is Outcome.Bad -> this
    Outcome.Pending -> Outcome.Pending
}

fun <T> Outcome<T>.orElse(default: T): T = when (this) {
    is Outcome.Good -> value
    else -> default
}

fun <T> Outcome<T>.describe(): String = when (this) {
    is Outcome.Good -> "good(${this.value})"
    is Outcome.Bad -> "bad(${reason})"
    Outcome.Pending -> "pending"
}

class Bank {
    private val balances = sortedMapOf<String, Long>()
    private val journal = ArrayList<String>()

    fun open(name: String, initial: Long = 0L): Outcome<Long> {
        if (name in balances) return Outcome.Bad("exists: $name")
        balances[name] = initial
        journal += "open $name"
        return Outcome.Good(initial)
    }

    fun transfer(from: String, to: String, amount: Long): Outcome<Long> {
        val src = balances[from] ?: return Outcome.Bad("no account $from")
        if (!balances.containsKey(to)) return Outcome.Bad("no account $to")
        if (amount <= 0L) return Outcome.Bad("amount must be positive")
        if (src < amount) return Outcome.Bad("insufficient: $src < $amount")
        balances[from] = src - amount
        balances[to] = balances.getValue(to) + amount
        journal += "move $amount $from->$to"
        return Outcome.Good(balances.getValue(from))
    }

    fun settle(): Outcome<Int> = if (journal.isEmpty()) Outcome.Pending else Outcome.Good(journal.size)

    fun balances(): Map<String, Long> = balances

    fun journal(): List<String> = journal.toList()
}

fun main() {
    val bank = Bank()
    println(bank.open("ann", 500L).describe())
    println(bank.open("ben").describe())
    println(bank.open("ann").describe())
    println(bank.settle().describe())

    val steps = listOf(
        Triple("ann", "ben", 120L),
        Triple("ben", "cat", 5L),
        Triple("ben", "ann", 1000L),
        Triple("ann", "ben", -3L),
    )
    val results = steps.map { (a, b, n) -> bank.transfer(a, b, n) }
    results.forEach { println(it.describe()) }

    val doubled = results[0].map { it * 2 }
    println(doubled.describe())
    println(results[1].map { it * 2 }.describe())
    println(results[1].orElse(-1L))
    println(results[0].orElse(-1L))
    println(Outcome.Pending.map { 1 }.describe())

    println(bank.balances())
    println(bank.journal())
    println(bank.open("cat").orElse(0L))

    val good = results.filterIsInstance<Outcome.Good<Long>>().sumOf { it.value }
    println("sum of good=$good")
    val bads = results.filterIsInstance<Outcome.Bad>().map { it.reason }
    println(bads)
    println(results.count { it is Outcome.Pending })
    val total = bank.balances().values.fold(0L) { acc, v -> acc + v }
    println("total=$total")
    println(bank.balances().filterValues { it > 100L }.keys)
    println(bank.balances().minByOrNull { it.value }?.key)
    println(Outcome.Good(listOf(1, 2)).map { it.size }.describe())
}
