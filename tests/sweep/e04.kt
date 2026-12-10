// A bank ledger: a custom exception hierarchy, a sealed transaction type with an abstract property,
// a private constructor with a companion factory, Delegates.vetoable for a limit, try/catch/finally.
import kotlin.properties.Delegates

open class LedgerException(msg: String) : RuntimeException(msg)

class Overdraft(val account: String, val short: Long) : LedgerException("overdraft $account by $short")

class Frozen(account: String) : LedgerException("frozen $account")

sealed class Tx {
    abstract val amount: Long

    data class Deposit(override val amount: Long, val memo: String = "") : Tx()
    data class Withdraw(override val amount: Long) : Tx()
    data class Transfer(override val amount: Long, val to: String) : Tx()
}

class Account private constructor(val id: String, opening: Long) {
    var balance: Long = opening
        private set
    var frozen: Boolean = false
    private val history = ArrayList<Tx>()

    var limit: Long by Delegates.vetoable(500L) { _, old, new ->
        println("limit $old -> $new?")
        new >= 0
    }

    fun post(tx: Tx): Long {
        if (frozen) throw Frozen(id)
        when (tx) {
            is Tx.Deposit -> balance += tx.amount
            is Tx.Withdraw, is Tx.Transfer -> {
                val need = tx.amount
                if (need > balance + limit) throw Overdraft(id, need - balance - limit)
                balance -= need
            }
        }
        history += tx
        return balance
    }

    fun historySummary(): String =
        history.joinToString(prefix = "[", postfix = "]") { it::class.simpleName ?: "?" }

    companion object {
        const val MIN_OPEN = 10L
        var created = 0
            private set

        fun open(id: String, opening: Long): Account {
            require(opening >= MIN_OPEN) { "too small: $opening" }
            created++
            return Account(id, opening)
        }
    }
}

fun main() {
    val acc = Account.open("ACC-1", 100)
    val attempts = listOf(
        Tx.Deposit(50, "pay"),
        Tx.Withdraw(120),
        Tx.Transfer(400, "ACC-2"),
        Tx.Withdraw(900),
        Tx.Deposit(7),
    )
    var failures = 0
    for (tx in attempts) {
        try {
            println("after ${tx.amount}: ${acc.post(tx)}")
        } catch (e: Overdraft) {
            failures++
            println("reject: ${e.message} short=${e.short}")
        } catch (e: LedgerException) {
            println("ledger: ${e.message}")
        } finally {
            println("checked ${tx::class.simpleName}")
        }
    }
    println("failures=$failures balance=${acc.balance}")
    acc.limit = 1000
    println("limit=${acc.limit}")
    acc.limit = -5
    println("limit=${acc.limit}")
    println(acc.historySummary())
    acc.frozen = true
    try {
        acc.post(Tx.Deposit(1))
    } catch (e: Frozen) {
        println(e.message)
    }
    val copy = Tx.Deposit(3, "copy").copy(memo = "again")
    val (amt, memo) = copy
    println("$amt $memo $copy")
    println(Account.created)
    try {
        Account.open("X", 2)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(Account.MIN_OPEN + Account.created)
    println(Tx.Withdraw(5).amount + Tx.Transfer(6, "q").amount)
}
