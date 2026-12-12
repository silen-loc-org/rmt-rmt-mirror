@JvmInline
value class Meters(val v: Double) {
    fun plus(o: Meters): Meters = Meters(v + o.v)
    fun same(o: Meters): Boolean = v == o.v
}

@JvmInline
value class Ratio(val f: Float) {
    fun half(): Float = f / 2
}

@JvmInline
value class Glyph(val c: Char) {
    fun upper(): Char = c.uppercaseChar()
}

@JvmInline
value class Enabled(val on: Boolean) {
    fun negate(): Boolean = !on
}

@JvmInline
value class Small(val s: Short)

@JvmInline
value class Tiny(val b: Byte)

fun main() {
    val m = Meters(2.5).plus(Meters(1.0))
    println(m.v)
    println(m.same(Meters(3.5)))
    val boxed: Any = m
    println(boxed)
    println(boxed.hashCode())
    println(boxed == Meters(3.5))
    println(boxed.equals(Meters(0.0)))
    println(Meters(Double.NaN) == Meters(Double.NaN))

    val r = Ratio(3.0f)
    println(r.half())
    val rb: Any = r
    println(rb)
    println(rb.hashCode())
    println(rb == Ratio(3.0f))

    val g = Glyph('a')
    println(g.upper())
    val gb: Any = g
    println(gb)
    println(gb.hashCode())
    println(gb == Glyph('a'))
    println(gb.equals(Glyph('b')))

    val e = Enabled(true)
    println(e.negate())
    val eb: Any = e
    println(eb)
    println(eb.hashCode())
    println(eb == Enabled(false))

    val s = Small(7)
    val sb: Any = s
    println(sb)
    println(sb.hashCode())
    println(sb == Small(7))
    val t = Tiny(-3)
    val tb: Any = t
    println(tb)
    println(tb.hashCode())
    println(tb.equals(Tiny(-3)))
}
