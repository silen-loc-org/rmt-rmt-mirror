fun total(vararg xs: Int): Int { var s = 0; for (x in xs) s += x; return s }
fun longs(vararg xs: Long): Long { var s = 0L; for (x in xs) s += x; return s }
fun chars(vararg xs: Char): String = xs.concatToString()
fun dbls(vararg xs: Double): Double { var s = 0.0; for (x in xs) s += x; return s }
fun flts(vararg xs: Float): Float { var s = 0f; for (x in xs) s += x; return s }
fun bytes(vararg xs: Byte): Int { var s = 0; for (x in xs) s += x; return s }
fun shorts(vararg xs: Short): Int { var s = 0; for (x in xs) s += x; return s }
fun flags(vararg xs: Boolean): Int = xs.count { it }

fun main() {
    val a = intArrayOf(4, 5)
    println(total(*a))
    println(total(1, *a, 2))
    println(total(*a, 7))
    println(total(*intArrayOf(4, 5)))
    println(total(1, *intArrayOf(4, 5)))
    val l = longArrayOf(1L, 2L)
    println(longs(*l))
    println(longs(3L, *l))
    val c = charArrayOf('a', 'b')
    println(chars(*c))
    println(chars('x', *c))
    println(dbls(0.5, *doubleArrayOf(1.0, 2.0)))
    println(flts(*floatArrayOf(1.5f)))
    println(bytes(1, *byteArrayOf(5)))
    println(shorts(*shortArrayOf(2, 3)))
    println(flags(true, *booleanArrayOf(false, true)))
    println(total())
}
