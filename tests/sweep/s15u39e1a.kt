// Value class getters with block bodies and locals: nested same-name locals, a loop, destructuring, a member that calls them.
@JvmInline
value class Packed(val raw: Int) {
    val half: Int
        get() {
            val h = raw / 2
            return h
        }

    val mixed: Int
        get() {
            if (this.raw > 2) {
                val t = this.raw / 2
                return t
            }
            val t = this.raw * 3
            var acc = 0
            for (i in 0 until 3) {
                val step = i + t
                acc += step
            }
            return acc
        }

    val pair: Int
        get() {
            val (a, b) = Pair(raw, 5)
            val c = a + b
            return c
        }

    val label: String
        get() {
            val s = if (raw > 10) "big" else "small"
            return s.uppercase()
        }

    fun sumOfParts(): Int = half + mixed + pair
}

fun main() {
    val p = Packed(20)
    println(p.half)
    println(p.pair)
    println(p.label)
    println(p.sumOfParts())
    println(Packed(1).mixed)
    println(Packed(9).mixed)
    println(Packed(-7).pair)
    println(Packed(3).label)
    val any: Any = p
    println(any)
    println(any == Packed(20))
    println(listOf(Packed(1), Packed(2)).map { it.mixed })
}
