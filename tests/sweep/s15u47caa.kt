// try/catch/finally with a local in the try and a catch variable: each scope has one finally gap (row 15u47caa).
open class Fault(message: String) : Exception(message)

class Short(val needed: Int, val available: Int) : Fault("need $needed, have $available")

class Vault(private var balance: Int) {
    fun take(amount: Int): Int {
        if (amount > balance) throw Short(amount, balance)
        balance -= amount
        return balance
    }
}

val trace = StringBuilder()

fun attempt(v: Vault, amount: Int): String {
    try {
        val left = v.take(amount)
        return "ok left=$left"
    } catch (e: Short) {
        return "short by ${e.needed - e.available}"
    } catch (e: Fault) {
        return "fault: ${e.message}"
    } finally {
        trace.append("[try $amount]")
    }
}

fun main() {
    val v = Vault(50)
    println(attempt(v, 20))
    println(attempt(v, 40))
    println(attempt(v, 1))
    println(trace)
}
