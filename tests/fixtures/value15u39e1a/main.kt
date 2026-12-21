@JvmInline
value class Packed(val raw: Int) {
    val half: Int
        get() {
            val h = raw / 2
            return h
        }

    val quarter: Int
        get() {
            val h = raw / 4
            val q = h / 2
            return q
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

    fun sumOfParts(): Int = half + quarter + pair
}

fun main() {
    val p = Packed(20)
    println(p.half)
    println(p.quarter)
    println(p.pair)
    println(p.sumOfParts())
    println(Packed(1).mixed)
    println(Packed(9).mixed)
    val any: Any = p
    println(any)
}
