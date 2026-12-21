class InsufficientFunds(val needed: Int, val available: Int) :
    Exception("needed $needed but only $available available")

class AccountLocked(val id: String) : RuntimeException("account $id is locked")

class Account(val id: String, initial: Int) {
    var balance: Int = initial
        private set
    var locked = false
    private val history = mutableListOf<String>()

    fun deposit(amount: Int) {
        require(amount > 0) { "deposit must be positive: $amount" }
        check(!locked) { "cannot deposit into locked $id" }
        balance += amount
        history.add("+$amount")
    }

    fun withdraw(amount: Int) {
        if (locked) throw AccountLocked(id)
        if (amount > balance) throw InsufficientFunds(amount, balance)
        balance -= amount
        history.add("-$amount")
    }

    fun history(): String = history.joinToString(" ")
}

fun transfer(from: Account, to: Account, amount: Int): Boolean {
    try {
        from.withdraw(amount)
        to.deposit(amount)
        return true
    } catch (e: InsufficientFunds) {
        println("transfer failed: ${e.message}")
        return false
    } catch (e: AccountLocked) {
        println("locked: ${e.id}")
        return false
    } finally {
        println("transfer attempt $amount from ${from.id} to ${to.id}")
    }
}

fun parseAmount(text: String): Int {
    try {
        return text.trim().toInt()
    } catch (e: NumberFormatException) {
        return -1
    }
}

fun main() {
    val alice = Account("alice", 100)
    val bob = Account("bob", 20)
    println(transfer(alice, bob, 30))
    println(transfer(bob, alice, 500))
    alice.locked = true
    println(transfer(alice, bob, 1))
    alice.locked = false
    try {
        bob.deposit(-5)
    } catch (e: IllegalArgumentException) {
        println("caught: ${e.message}")
    }
    for (raw in listOf(" 42 ", "x1", "7")) {
        val amount = parseAmount(raw)
        if (amount < 0) {
            println("bad input '$raw'")
        } else {
            println("parsed $amount")
        }
    }
    println("alice=${alice.balance} bob=${bob.balance}")
    println("alice history: ${alice.history()}")
    println("bob history: ${bob.history()}")
    val result = runCatching { bob.withdraw(10_000) }
    println(result.isFailure)
}
