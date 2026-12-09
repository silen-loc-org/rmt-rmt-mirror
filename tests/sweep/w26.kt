class Account(initial: Int) { var balance = initial; private set
    fun withdraw(a: Int) { if (a > balance) throw IllegalStateException("insufficient"); balance -= a } }
fun main() { val a = Account(10); a.withdraw(3); println(a.balance); try { a.withdraw(100) } catch (e: Exception) { println("${e::class.simpleName}: ${e.message}") } }
