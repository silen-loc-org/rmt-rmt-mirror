class Account private constructor(val owner: String, private var balance: Long) {
    companion object Factory {
        private var opened = 0
        fun open(owner: String, initial: Long = 0L): Account {
            opened++
            return Account(owner, initial)
        }
        fun openedCount(): Int = opened
    }

    fun deposit(amount: Long): Account {
        require(amount > 0) { "deposit must be positive" }
        balance += amount
        return this
    }

    fun withdraw(amount: Long) {
        if (amount > balance) throw InsufficientFunds(owner, amount - balance)
        balance -= amount
    }

    fun balance(): Long = balance

    override fun toString(): String = "$owner:$balance"
}

class InsufficientFunds(val who: String, val short: Long) : Exception("$who is short by $short")

class Ledger {
    private val entries = mutableListOf<String>()

    fun transfer(from: Account, to: Account, amount: Long): Boolean {
        return try {
            from.withdraw(amount)
            to.deposit(amount)
            entries += "ok:${from.owner}->${to.owner}:$amount"
            true
        } catch (e: InsufficientFunds) {
            entries += "fail:${e.message}"
            false
        } finally {
            entries += "audit"
        }
    }

    fun report(): String = entries.withIndex().joinToString("\n") { (i, s) -> "${i + 1}. $s" }
}

object Clock {
    private var ticks = 0L
    fun tick(): Long = ++ticks
    fun reset() {
        ticks = 0
    }
}

fun main() {
    val ann = Account.open("ann", 100)
    val ben = Account.open("ben")
    val cyd = Account.Factory.open("cyd", 5L)
    println(Account.openedCount())
    println(ben.deposit(20).deposit(30))
    println(ann)

    val ledger = Ledger()
    println(ledger.transfer(ann, ben, 60))
    println(ledger.transfer(cyd, ann, 50))
    println(ledger.transfer(ben, cyd, 10))
    println(ledger.report())
    println("balances ${ann.balance()} ${ben.balance()} ${cyd.balance()}")

    try {
        ann.deposit(-1)
    } catch (e: IllegalArgumentException) {
        println("rejected: ${e.message}")
    }

    try {
        cyd.withdraw(1000)
    } catch (e: InsufficientFunds) {
        println("${e.who} short ${e.short} ${e.message}")
    }

    repeat(3) { Clock.tick() }
    println(Clock.tick())
    Clock.reset()
    println(Clock.tick())
    println(Account.Factory.openedCount())
    val accounts = listOf(ann, ben, cyd)
    println(accounts.sumOf { it.balance() } + accounts.size)
}
