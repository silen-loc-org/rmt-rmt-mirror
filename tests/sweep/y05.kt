// Objects and companions: singleton state, a companion factory, and const vals.
object Counter {
    private var count = 0
    val label = "counter"
    fun next(): Int = ++count
    fun reset() {
        count = 0
    }
    val current: Int get() = count
}

class Account private constructor(val owner: String, initial: Long) {
    var balance: Long = initial
        private set

    fun deposit(amount: Long): Account {
        require(amount > 0) { "amount must be positive: $amount" }
        balance += amount
        return this
    }

    override fun toString(): String = "Account($owner, $balance)"

    companion object {
        const val MAX_BALANCE = 1_000_000L
        private var created = 0

        fun open(owner: String, initial: Long = 0L): Account {
            created++
            return Account(owner, minOf(initial, MAX_BALANCE))
        }

        val createdCount: Int get() = created
    }
}

fun main() {
    println(Counter.next())
    println(Counter.next())
    println(Counter.label + " " + Counter.current)
    Counter.reset()
    println(Counter.current)

    val a = Account.open("ann", 50)
    val b = Account.open("bob", 2_000_000)
    println(a)
    println(b)
    a.deposit(25).deposit(5)
    println(a.balance)
    println(Account.createdCount)
    println(Account.MAX_BALANCE / 1000)
    try {
        a.deposit(-1)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    val other = Account::class.java.simpleName
    println(other)
    println(listOf(a, b).sumOf { it.balance })
    println(Counter === Counter)
}
