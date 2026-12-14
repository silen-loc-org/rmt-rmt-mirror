fun pick(c: Boolean): Int = if (c) 1 else 2

fun main() {
    val r = run { Unit }
    println(r)
    val n = run { 2 }
    println(n)
    val p = run { println(2) }
    println(p)
    val q = run { pick(true) }
    println(q)
    val s = run { println("x") }
    println(s)
}
