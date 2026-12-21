data class Point3(val x: Int, val y: Int, val z: Int)

data class Pair2<A, B>(val first: A, val second: B)

fun parts(s: String): Pair2<String, Int> {
    val (name, num) = s.split(':')
    return Pair2(name.trim(), num.trim().toInt())
}

fun minmax(xs: IntArray): Pair<Int, Int> {
    var lo = Int.MAX_VALUE
    var hi = Int.MIN_VALUE
    for (x in xs) {
        if (x < lo) lo = x
        if (x > hi) hi = x
    }
    return lo to hi
}

fun charStats(s: String): IntArray {
    val out = IntArray(3)
    for (c in s) {
        when {
            c.isDigit() -> out[0]++
            c.isLetter() -> out[1]++
            else -> out[2]++
        }
    }
    return out
}

fun rot13(c: Char): Char = when (c) {
    in 'a'..'m', in 'A'..'M' -> c + 13
    in 'n'..'z', in 'N'..'Z' -> c - 13
    else -> c
}

fun nextLetter(c: Char): Char = if (c == 'z') 'a' else c + 1

fun main() {
    val (x, y, z) = Point3(3, -4, 12)
    println("$x $y $z")
    val p = Point3(1, 2, 3)
    val (_, mid, _) = p
    println(mid)
    println(p.copy(z = 0).toString())
    val (a, b) = parts("  apples : 12 ")
    println("$a=$b")
    println(parts("pears:7").second * 2)

    val (lo, hi) = minmax(intArrayOf(4, -2, 9, 0))
    println("lo=$lo hi=$hi span=${hi - lo}")

    for ((index, value) in listOf("x", "y").withIndex()) println("$index->$value")
    val map = mapOf("k1" to 1, "k2" to 2)
    for ((k, v) in map) print("$k:$v ")
    println()

    val stats = charStats("abc 123 !!")
    println(stats.toList())
    val (digits, letters, others) = stats
    println(digits + letters * 10 + others * 100)

    val word = "Hello"
    println(word.map { rot13(it) }.joinToString(""))
    println(word.map { rot13(rot13(it)) }.joinToString(""))
    println("xyz".map { nextLetter(it) }.joinToString(""))
    println('a' + 2)
    println('z' - 'a')
    println(('a' + 25).code)
    println('7'.digitToInt() * 3)
    println(Char(66).toString() + Char(0x263A).code.toString())
    println('A'.code.toString(2).padStart(8, '0'))
    println(('a'..'e').step(2).joinToString(""))
    println(('a'..'e').reversed().toList())

    val code = "Kotlin".fold(0) { acc, c -> (acc * 33 + c.code) and 0xFFFF }
    println(code)
    println(code.toString(16))
    val (q, r) = (-17 / 5) to (-17 % 5)
    println("$q $r")
    val (fd, fm) = Math.floorDiv(-17, 5) to Math.floorMod(-17, 5)
    println("$fd $fm")
}
