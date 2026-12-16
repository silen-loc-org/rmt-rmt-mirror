fun pick(flag: Boolean): Int {
    val r = if (flag) with("abc") { length } else 0
    val t = with("xy") { toString() }
    return r + t.length
}

fun other(flag: Boolean): String {
    val a = if (!flag) "left" else "right"
    val b = with(StringBuilder()) { append(a); toString() }
    return b + a.length
}

fun main() {
    println(pick(true))
    println(pick(false))
    println(other(true))
    println(other(false))
    val n = 3
    val m = if (n > 2) with("ab") { length * 2 } else 1
    val k = with("tail") { length }
    println(m + k)
    val u = with("ef") { uppercase() }
    println(u.length)
}
