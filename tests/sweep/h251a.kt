import java.util.TreeMap

class InsufficientFunds(val account: String, val needed: Long) : Exception("insufficient funds in $account: need $needed")

sealed class Tx {
    abstract val account: String
    data class Deposit(override val account: String, val amount: Long) : Tx()
    data class Withdraw(override val account: String, val amount: Long) : Tx()
    data class Transfer(val from: String, val to: String, val amount: Long) : Tx() {
        override val account: String get() = from
    }
}

class Ledger {
    private val balances = TreeMap<String, Long>()
    private val history = mutableListOf<String>()
    var rejected = 0
        private set

    fun balanceOf(acc: String): Long = balances[acc] ?: 0L

    private fun validate(tx: Tx) {
        when (tx) {
            is Tx.Deposit -> require(tx.amount > 0) { "deposit must be positive: ${tx.amount}" }
            is Tx.Withdraw -> {
                require(tx.amount > 0) { "withdraw must be positive: ${tx.amount}" }
                if (balanceOf(tx.account) < tx.amount) throw InsufficientFunds(tx.account, tx.amount - balanceOf(tx.account))
            }
            is Tx.Transfer -> {
                require(tx.from != tx.to) { "self transfer on ${tx.from}" }
                validate(Tx.Withdraw(tx.from, tx.amount))
            }
        }
    }

    fun apply(tx: Tx): Boolean {
        return try {
            validate(tx)
            when (tx) {
                is Tx.Deposit -> balances[tx.account] = balanceOf(tx.account) + tx.amount
                is Tx.Withdraw -> balances[tx.account] = balanceOf(tx.account) - tx.amount
                is Tx.Transfer -> {
                    balances[tx.from] = balanceOf(tx.from) - tx.amount
                    balances[tx.to] = balanceOf(tx.to) + tx.amount
                }
            }
            history += "ok ${tx::class.simpleName}"
            true
        } catch (e: InsufficientFunds) {
            rejected++
            history += "funds: ${e.message}"
            false
        } catch (e: IllegalArgumentException) {
            rejected++
            history += "invalid: ${e.message}"
            false
        } finally {
            history += "after ${tx.account}"
        }
    }

    fun report(): String = buildString {
        for ((acc, bal) in balances) {
            append(acc.padEnd(6, '.'))
            append(bal.toString().padStart(8))
            appendLine()
        }
        append("total=").append(balances.values.sum())
    }

    fun history(): List<String> = history.toList()
}

fun main() {
    val ledger = Ledger()
    val txs = listOf(
        Tx.Deposit("alice", 500),
        Tx.Deposit("bob", 120),
        Tx.Withdraw("bob", 200),
        Tx.Transfer("alice", "bob", 175),
        Tx.Transfer("bob", "bob", 5),
        Tx.Deposit("carol", -3),
        Tx.Withdraw("alice", 325),
        Tx.Transfer("bob", "carol", 300),
        Tx.Withdraw("carol", 0),
    )
    val results = txs.map { ledger.apply(it) }
    println(results)
    println("accepted=${results.count { it }} rejected=${ledger.rejected}")
    println(ledger.report())
    ledger.history().forEachIndexed { i, line -> println("$i: $line") }

    val byAccount = txs.groupBy { it.account }
    for ((acc, list) in byAccount.toSortedMap()) {
        val kinds = list.map { it::class.simpleName ?: "?" }.distinct().sorted()
        println("$acc -> ${list.size} $kinds")
    }
    val biggest = txs.maxByOrNull {
        when (it) {
            is Tx.Deposit -> it.amount
            is Tx.Withdraw -> it.amount
            is Tx.Transfer -> it.amount
        }
    }
    println("biggest: $biggest")
    println(Tx.Transfer("x", "y", 1) == Tx.Transfer("x", "y", 1))
}
