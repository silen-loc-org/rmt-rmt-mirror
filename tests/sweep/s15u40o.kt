// Safe calls on an `Int?` var that a lambda reassigns (row 15u40o): the receiver is a smart cast of a captured
// local read in an inlined `map`. Each variant prints its values, so the run checks the unboxing at run time.
fun running(xs: List<Int?>): List<Int?> {
    var acc: Int? = 0
    return xs.map { x ->
        acc = if (x == null) null else acc?.plus(x)
        acc
    }
}

fun capRead(acc: Int?, xs: List<Int?>): List<Int?> {
    return xs.map { x -> acc?.plus(x ?: 0) }
}

fun loopAssign(xs: List<Int?>): Int? {
    var acc: Int? = 0
    for (x in xs) {
        acc = if (x == null) null else acc?.plus(x)
    }
    return acc
}

fun plain(a: Int?, b: Int): Int? {
    val r = a?.plus(b)
    return r
}

fun main() {
    println(running(listOf(1, 2, null, 4)))
    println(running(listOf(5, 5)))
    println(capRead(10, listOf(1, null, 3)))
    println(loopAssign(listOf(1, 2)))
    println(loopAssign(listOf(1, null, 2)))
    println(plain(3, 4))
    println(plain(null, 4))
}
