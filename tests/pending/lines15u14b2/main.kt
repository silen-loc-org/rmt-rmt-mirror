fun parse(s: String): Int = try { s.toInt() } catch (e: NumberFormatException) { -1 } finally { println("parsed $s") }
class Account(initial: Int) { var balance = initial; private set
    fun withdraw(a: Int) { if (a > balance) throw IllegalStateException("insufficient"); balance -= a } }
fun check(n: String?): Int { try { println(n!!.length) } catch (e: NullPointerException) { println("npe") }; return 0 }
fun main() { println(parse("12")); println(parse("x")); val a = Account(10); a.withdraw(3); println(a.balance); try { a.withdraw(100) } catch (e: Exception) { println("${e::class.simpleName}: ${e.message}") }; println(check(null)) }
