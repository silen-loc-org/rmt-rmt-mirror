open class BankException(message: String) : Exception(message)

class InsufficientFunds(val needed: Int, val available: Int) :
    BankException("need $needed, have $available")

class Account(val id: String, private var balance: Int) {
    fun withdraw(amount: Int): Int {
        if (amount > balance) throw InsufficientFunds(amount, balance)
        balance -= amount
        return balance
    }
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

fun main() {
    val acc = Account("A1", 50)
    println(attempt(acc, 20))
    println(attempt(acc, 40))
    println(log)
}
