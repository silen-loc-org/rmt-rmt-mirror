// Array<Char> and Array<Boolean>: iterate, write, count, compare, boxed with generic helpers.
fun countVowels(cs: Array<Char>): Int {
    var n = 0
    for (c in cs) if (c in "aeiou") n++
    return n
}

fun flip(bs: Array<Boolean>) {
    for (i in bs.indices) bs[i] = !bs[i]
}

fun <T> lastOf(xs: Array<T>): T = xs[xs.size - 1]

fun main() {
    val cs: Array<Char> = "hello world".toList().toTypedArray()
    println(countVowels(cs))
    cs[0] = cs[0].uppercaseChar()
    println(cs.joinToString(""))
    val next = Array<Char>(3) { ('a' + it) }
    println(next.toList())
    println(next[1] < next[2])
    println(lastOf(next))
    val bs: Array<Boolean> = arrayOf(true, false, true)
    flip(bs)
    println(bs.toList())
    var yes = 0
    for (b in bs) if (b) yes++
    println(yes)
    val flags = Array<Boolean>(2) { it == 0 }
    println(flags[0] && !flags[1])
    println(bs.count { it } + cs.size)
    val first: Boolean = bs[0] || flags[1]
    println(first)
    println(lastOf(flags) == bs[1])
}
