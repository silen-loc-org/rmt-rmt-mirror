fun ai(n: Int) = Integer.valueOf(n)
fun al(n: Long) = java.lang.Long.valueOf(n)

fun one(n: Int): Int = when (ai(n)) {
    1 -> 10
    else -> 20
}

fun four(n: Int): Int = when (ai(n)) {
    1 -> 10
    2, 5 -> 30
    3 -> 40
    4 -> 50
    else -> 20
}

fun longs(n: Long): Long = when (al(n)) {
    1L -> 10L
    2L -> 20L
    else -> 0L
}

fun stmt(n: Int) {
    when (ai(n)) {
        7 -> println("seven")
        8 -> println("eight")
    }
}

fun main() {
    println(one(1)); println(one(4))
    println(four(2)); println(four(5)); println(four(9))
    println(longs(2)); println(longs(7))
    stmt(7); stmt(9)
}
