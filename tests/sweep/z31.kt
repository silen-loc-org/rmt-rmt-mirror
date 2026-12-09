// Division and remainder with negative operands: %, rem, mod, floorDiv, floorMod, compound %= and /=, Int.MIN_VALUE % -1.
fun modPos(a: Int, m: Int): Int = ((a % m) + m) % m

fun main() {
    println(-7 % 3)
    println(7 % -3)
    println(-7 / 2)
    println(-7 shr 1)
    println(-7 ushr 28)
    println(modPos(-7, 3))
    println(-7L % 3L)
    println(Int.MIN_VALUE % -1)
    println(Long.MIN_VALUE / -1L)
    println(13.rem(-4))
    println((-13).mod(4))
    println((-13).floorDiv(4))
    println(Math.floorMod(-13L, 4L))
    val xs = listOf(10, -10, 7)
    println(xs.map { it % 4 })
    var t = 100
    t %= 7
    t -= 3
    println(t)
    var u = -100L
    u /= 3
    u %= 5
    println(u)
    println(5.0 % -3)
    println(1_000_000_007L * 1_000_000_007L % 998244353L)
    println(0 % 5 + 5 % 1)
    val r = (1 until 20).filter { it % 6 == 0 || it % 7 == 0 }
    println(r)
    val divisor = xs.size - 3
    println(xs.map { if (divisor == 0) 0 else it / divisor }.size)
}
