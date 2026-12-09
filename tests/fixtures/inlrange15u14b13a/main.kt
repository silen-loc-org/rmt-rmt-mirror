fun primes(limit: Int): List<Int> = (2..limit).filter { n -> (2 until n).none { n % it == 0 } }

fun noneDivides(n: Int): Boolean = (2 until n).none { it % 3 == 0 }

fun allPositive(n: Int): Boolean = (2 until n).all { it > 0 }

fun anyEqual(n: Int): Boolean = (2 until n).any { it == n }

fun printAll(n: Int) {
    (2 until n).forEach { println(it) }
}

fun noneLong(n: Long): Boolean = (2L until n).none { it % 3L == 0L }

fun sumLong(n: Long): Long {
    var s = 0L
    (1L..n).forEach { s += it }
    return s
}

fun main() {
    println(primes(50))
    println(noneDivides(7))
    println(allPositive(7))
    println(anyEqual(7))
    printAll(4)
    println(noneLong(7L))
    println(sumLong(4L))
}
