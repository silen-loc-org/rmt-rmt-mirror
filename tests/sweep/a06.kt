// Custom exceptions, try/catch/finally, nested handlers, and runCatching.
open class BankException(message: String) : Exception(message)

class InsufficientFunds(val needed: Int, val available: Int) :
    BankException("need $needed, have $available")

class AccountLocked(val id: String) : BankException("locked: $id")

class Account(val id: String, private var balance: Int, var locked: Boolean = false) {
    fun withdraw(amount: Int): Int {
        if (locked) throw AccountLocked(id)
        if (amount > balance) throw InsufficientFunds(amount, balance)
        balance -= amount
        return balance
    }

    fun balance(): Int = balance
}

val log = StringBuilder()

fun attempt(acc: Account, amount: Int): String {
    try {
        val left = acc.withdraw(amount)
        return "ok left=$left"
    } catch (e: InsufficientFunds) {
        return "short by ${e.needed - e.available}"
    } catch (e: BankException) {
        return "bank: ${e.message}"
    } finally {
        log.append("[try $amount]")
    }
}

fun parseAmount(s: String): Int {
    return try {
        s.trim().toInt()
    } catch (e: NumberFormatException) {
        -1
    }
}

fun nested(n: Int): Int {
    var steps = 0
    try {
        try {
            if (n < 0) throw IllegalArgumentException("negative")
            steps += 10
            if (n == 0) throw ArithmeticException("zero")
            steps += 100 / n
        } finally {
            steps += 1
        }
    } catch (e: IllegalArgumentException) {
        steps = -100
    } catch (e: ArithmeticException) {
        steps = -200
    }
    return steps
}

fun main() {
    val acc = Account("A1", 50)
    println(attempt(acc, 20))
    println(attempt(acc, 40))
    acc.locked = true
    println(attempt(acc, 1))
    println(log)
    println(parseAmount(" 42 "))
    println(parseAmount("4x2"))
    for (n in listOf(-1, 0, 5)) println("nested($n)=${nested(n)}")
    val r = runCatching { acc.withdraw(999) }
    println(r.isFailure)
    println(r.exceptionOrNull()?.message)
    val ok = runCatching { parseAmount("8") * 2 }.getOrElse { 0 }
    println(ok)
    try {
        throw BankException("generic")
    } catch (e: Exception) {
        println("caught ${e.javaClass.simpleName}: ${e.message}")
    }
    println(acc.balance())
}
