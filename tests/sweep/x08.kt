class MyErr(msg: String, val code: Int) : Exception(msg)
fun risky(n: Int): Int { if (n > 2) throw MyErr("too big", n); return n * 10 }
fun main() { for (i in 1..4) { try { println(risky(i)) } catch (e: MyErr) { println("${e.message} ${e.code}") } } }
